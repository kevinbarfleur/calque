"""Spike: run a Godot scene inside a host window, the way the Godot editor embeds its running game.

    python -X utf8 -B spikes/live-embed/host.py --godot <Godot exe> --project <dir with project.godot>
                                                --scene <res://...tscn> --out <dir> [--audio-driver Dummy]

Run it on the game project's private desktop (experiences/outillage/godot-bureau) so nothing appears in front of
the owner. Godot is started with `--wid <host window>`: on Windows, Godot 4.8 then creates its main window as a
borderless popup owned by the host, without a taskbar entry (DisplayServerWindows::_get_window_style, p_embed_child),
and leaves its placement to the host. The host does what the editor's EmbeddedProcess does: it finds Godot's window
by process id and keeps it over the host's viewport rectangle with SetWindowPos.

The script writes `result.json` (timings, window relationships, checks) and captures to --out, then closes Godot.
"""
import argparse
import ctypes
import ctypes.wintypes as wt
import json
import re
import subprocess
import time
from pathlib import Path

from PIL import Image, ImageStat

user32 = ctypes.WinDLL("user32", use_last_error=True)
gdi32 = ctypes.WinDLL("gdi32")
kernel32 = ctypes.WinDLL("kernel32")

LRESULT = ctypes.c_ssize_t
WNDPROC = ctypes.WINFUNCTYPE(LRESULT, wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM)
WNDENUMPROC = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)

WS_OVERLAPPEDWINDOW, WS_CLIPCHILDREN = 0x00CF0000, 0x02000000
WS_POPUP, WS_CHILD, WS_VISIBLE = 0x80000000, 0x40000000, 0x10000000
WS_EX_APPWINDOW, WS_EX_TOOLWINDOW = 0x00040000, 0x00000080
SW_SHOWNOACTIVATE, SW_SHOWNA, SW_HIDE = 4, 8, 0
SWP_NOZORDER, SWP_NOACTIVATE, SWP_NOOWNERZORDER = 0x0004, 0x0010, 0x0200
GW_OWNER, GWL_STYLE, GWL_EXSTYLE = 4, -16, -20
WM_DESTROY, WM_PAINT, WM_CLOSE, PM_REMOVE = 0x0002, 0x000F, 0x0010, 0x0001
PW_RENDERFULLCONTENT = 2


class WNDCLASSEXW(ctypes.Structure):
    _fields_ = [("cbSize", wt.UINT), ("style", wt.UINT), ("lpfnWndProc", WNDPROC), ("cbClsExtra", ctypes.c_int),
                ("cbWndExtra", ctypes.c_int), ("hInstance", wt.HINSTANCE), ("hIcon", wt.HICON),
                ("hCursor", wt.HANDLE), ("hbrBackground", wt.HBRUSH), ("lpszMenuName", wt.LPCWSTR),
                ("lpszClassName", wt.LPCWSTR), ("hIconSm", wt.HICON)]


class PAINTSTRUCT(ctypes.Structure):
    _fields_ = [("hdc", wt.HDC), ("fErase", wt.BOOL), ("rcPaint", wt.RECT), ("fRestore", wt.BOOL),
                ("fIncUpdate", wt.BOOL), ("rgbReserved", ctypes.c_byte * 32)]


class BITMAPINFOHEADER(ctypes.Structure):
    _fields_ = [("biSize", wt.DWORD), ("biWidth", wt.LONG), ("biHeight", wt.LONG), ("biPlanes", wt.WORD),
                ("biBitCount", wt.WORD), ("biCompression", wt.DWORD), ("biSizeImage", wt.DWORD),
                ("biXPelsPerMeter", wt.LONG), ("biYPelsPerMeter", wt.LONG), ("biClrUsed", wt.DWORD),
                ("biClrImportant", wt.DWORD)]


user32.DefWindowProcW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]
user32.DefWindowProcW.restype = LRESULT
user32.CreateWindowExW.restype = wt.HWND
user32.CreateWindowExW.argtypes = [wt.DWORD, wt.LPCWSTR, wt.LPCWSTR, wt.DWORD, ctypes.c_int, ctypes.c_int,
                                   ctypes.c_int, ctypes.c_int, wt.HWND, wt.HMENU, wt.HINSTANCE, wt.LPVOID]
user32.GetWindowLongPtrW.restype = ctypes.c_ssize_t
user32.GetWindowLongPtrW.argtypes = [wt.HWND, ctypes.c_int]
user32.GetWindow.restype = wt.HWND
user32.GetParent.restype = wt.HWND
user32.GetForegroundWindow.restype = wt.HWND
user32.SetWindowPos.argtypes = [wt.HWND, wt.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, wt.UINT]
user32.BeginPaint.restype = wt.HDC
gdi32.CreateSolidBrush.restype = wt.HBRUSH
gdi32.CreateCompatibleDC.restype = wt.HDC
gdi32.CreateCompatibleBitmap.restype = wt.HBITMAP
gdi32.SelectObject.restype = wt.HGDIOBJ
user32.GetDC.restype = wt.HDC
user32.GetDC.argtypes = [wt.HWND]
user32.ReleaseDC.argtypes = [wt.HWND, wt.HDC]
user32.FillRect.argtypes = [wt.HDC, ctypes.POINTER(wt.RECT), wt.HBRUSH]
user32.PrintWindow.argtypes = [wt.HWND, wt.HDC, wt.UINT]
user32.BeginPaint.argtypes = [wt.HWND, ctypes.POINTER(PAINTSTRUCT)]
user32.EndPaint.argtypes = [wt.HWND, ctypes.POINTER(PAINTSTRUCT)]
user32.GetWindow.argtypes = [wt.HWND, wt.UINT]
user32.GetParent.argtypes = [wt.HWND]
user32.ShowWindow.argtypes = [wt.HWND, ctypes.c_int]
user32.IsWindowVisible.argtypes = [wt.HWND]
user32.PostMessageW.argtypes = [wt.HWND, wt.UINT, wt.WPARAM, wt.LPARAM]
user32.DestroyWindow.argtypes = [wt.HWND]
user32.GetWindowRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
user32.GetClientRect.argtypes = [wt.HWND, ctypes.POINTER(wt.RECT)]
user32.ClientToScreen.argtypes = [wt.HWND, ctypes.POINTER(wt.POINT)]
user32.GetWindowThreadProcessId.argtypes = [wt.HWND, ctypes.POINTER(wt.DWORD)]
user32.GetClassNameW.argtypes = [wt.HWND, wt.LPWSTR, ctypes.c_int]
gdi32.CreateCompatibleDC.argtypes = [wt.HDC]
gdi32.CreateCompatibleBitmap.argtypes = [wt.HDC, ctypes.c_int, ctypes.c_int]
gdi32.SelectObject.argtypes = [wt.HDC, wt.HGDIOBJ]
gdi32.DeleteObject.argtypes = [wt.HGDIOBJ]
gdi32.DeleteDC.argtypes = [wt.HDC]
gdi32.CreateSolidBrush.argtypes = [wt.COLORREF]
gdi32.GetDIBits.argtypes = [wt.HDC, wt.HBITMAP, wt.UINT, wt.UINT, wt.LPVOID, ctypes.c_void_p, wt.UINT]

user32.SetForegroundWindow.argtypes = [wt.HWND]
user32.RegisterHotKey.argtypes = [wt.HWND, ctypes.c_int, wt.UINT, wt.UINT]
user32.UnregisterHotKey.argtypes = [wt.HWND, ctypes.c_int]
user32.InvalidateRect.argtypes = [wt.HWND, ctypes.c_void_p, wt.BOOL]
user32.DrawTextW.argtypes = [wt.HDC, wt.LPCWSTR, ctypes.c_int, ctypes.POINTER(wt.RECT), wt.UINT]
user32.GetDpiForWindow.argtypes = [wt.HWND]
user32.GetDpiForWindow.restype = wt.UINT
gdi32.SetBkMode.argtypes = [wt.HDC, ctypes.c_int]
gdi32.SetTextColor.argtypes = [wt.HDC, wt.COLORREF]
gdi32.CreateFontW.restype = wt.HFONT
gdi32.CreateFontW.argtypes = [ctypes.c_int] * 5 + [wt.DWORD] * 8 + [wt.LPCWSTR]

WM_HOTKEY, MOD_SHIFT, MOD_NOREPEAT, VK_ESCAPE, HOTKEY_ID = 0x0312, 0x0004, 0x4000, 0x1B, 1
DT_SINGLELINE, DT_VCENTER, DT_RIGHT, DT_END_ELLIPSIS = 0x20, 0x04, 0x02, 0x8000


def rgb(r, g, b):
    return r | g << 8 | b << 16  # COLORREF is BGR


# The host's stand-in layout, in pixels at 96 dpi: toolbar, sidebar, right panel and dock around the viewport.
TOOLBAR, SIDEBAR, RIGHT, DOCK = 44, 260, 320, 200
COLOURS = {"ground": rgb(14, 14, 16), "panel": rgb(27, 27, 30), "toolbar": rgb(32, 32, 36), "line": rgb(58, 58, 64),
           "text": rgb(237, 237, 239), "soft": rgb(160, 160, 168), "ok": rgb(109, 191, 139), "wait": rgb(224, 177, 95),
           "frame": rgb(109, 191, 139)}
# Shown in the dock; the main loop updates it and repaints the host when it changes.
STATE = {"scene": "", "keyboard": "starting", "scale": 1.0, "fps": None}


def layout(hwnd):
    k = STATE["scale"]
    return round(TOOLBAR * k), round(SIDEBAR * k), round(RIGHT * k), round(DOCK * k)


def paint(hwnd):
    ps = PAINTSTRUCT()
    hdc = user32.BeginPaint(hwnd, ctypes.byref(ps))
    rc = wt.RECT()
    user32.GetClientRect(hwnd, ctypes.byref(rc))
    tb, sb, rp, dk = layout(hwnd)
    k = STATE["scale"]

    def fill(l, t, r, b, colour):
        brush = gdi32.CreateSolidBrush(COLOURS[colour])
        user32.FillRect(hdc, ctypes.byref(wt.RECT(l, t, r, b)), brush)
        gdi32.DeleteObject(brush)

    fill(0, 0, rc.right, rc.bottom, "ground")
    fill(0, 0, rc.right, tb, "toolbar")
    fill(0, tb, sb, rc.bottom, "panel")
    fill(rc.right - rp, tb, rc.right, rc.bottom, "panel")
    fill(sb, rc.bottom - dk, rc.right - rp, rc.bottom, "panel")
    fill(0, tb - 1, rc.right, tb, "line")
    fill(sb - 1, tb, sb, rc.bottom, "line")
    fill(rc.right - rp, tb, rc.right - rp + 1, rc.bottom, "line")
    fill(sb, rc.bottom - dk, rc.right - rp, rc.bottom - dk + 1, "line")
    # a frame just around the game, so its edge reads even when the game is dark
    vx, vy, vr, vb = sb, tb, rc.right - rp, rc.bottom - dk
    focus = "ok" if STATE["keyboard"] == "game" else "line"
    fill(vx - 3, vy - 3, vr + 3, vy, focus)
    fill(vx - 3, vb, vr + 3, vb + 3, focus)
    fill(vx - 3, vy, vx, vb, focus)
    fill(vr, vy, vr + 3, vb, focus)
    gdi32.SetBkMode(hdc, 1)  # TRANSPARENT
    fonts = {}

    def text(x, y, w, h, t, colour="text", size=13, bold=False, flags=DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS):
        key = (size, bold)
        if key not in fonts:
            fonts[key] = gdi32.CreateFontW(-round(size * k), 0, 0, 0, 600 if bold else 400, 0, 0, 0, 1, 0, 0, 5, 0,
                                           "Segoe UI")
        gdi32.SelectObject(hdc, fonts[key])
        gdi32.SetTextColor(hdc, COLOURS[colour])
        user32.DrawTextW(hdc, t, -1, ctypes.byref(wt.RECT(round(x), round(y), round(x + w), round(y + h))), flags)

    p = 16 * k
    text(p, 0, 600 * k, tb, "Levelsmith  ·  Live spike", bold=True)
    text(rc.right - 700 * k - p, 0, 700 * k, tb, "Plain stand-in for the editor around the game, not the application",
         "soft", 12, flags=DT_SINGLELINE | DT_VCENTER | DT_RIGHT | DT_END_ELLIPSIS)
    text(p, tb + 10 * k, sb - 2 * p, 24 * k, "PROJECT", "soft", 11, True)
    text(p, tb + 34 * k, sb - 2 * p, 22 * k, "(the project tree goes here)", "soft", 12)
    text(rc.right - rp + p, tb + 10 * k, rp - 2 * p, 24 * k, "OUTLINER  ·  INSPECTOR", "soft", 11, True)
    text(rc.right - rp + p, tb + 34 * k, rp - 2 * p, 22 * k, "(entities and settings go here)", "soft", 12)
    dx, dy, dw = sb + p, rc.bottom - dk + 12 * k, rc.right - rp - sb - 2 * p
    text(dx, dy, dw, 24 * k, "LIVE", "soft", 11, True)
    fps = f"   ·   game at {STATE['fps']}" if STATE["fps"] else ""
    text(dx, dy + 26 * k, dw, 22 * k, STATE["scene"] + fps, "soft", 12)
    on_game = STATE["keyboard"] == "game"
    owner = {"game": "the game", "levelsmith": "Levelsmith"}.get(STATE["keyboard"], STATE["keyboard"])
    text(dx, dy + 56 * k, dw, 24 * k, f"Keyboard and mouse: {owner}", "ok" if on_game else "wait", 14, True)
    text(dx, dy + 86 * k, dw, 22 * k, "Click the game to play: it takes the keyboard and the mouse (the cursor hides).")
    text(dx, dy + 110 * k, dw, 22 * k, "Shift+Escape gives them back to Levelsmith. Escape alone stays the game's pause.")
    text(dx, dy + 134 * k, dw, 22 * k, "Close this window to stop the game.", "soft", 12)
    for f in fonts.values():
        gdi32.DeleteObject(f)
    user32.EndPaint(hwnd, ctypes.byref(ps))


def wnd_proc(hwnd, msg, wparam, lparam):
    if msg == WM_PAINT:
        paint(hwnd)
        return 0
    if msg == WM_HOTKEY and wparam == HOTKEY_ID:
        # Shift+Escape, wherever the keyboard is: Levelsmith takes it back from the game
        user32.SetForegroundWindow(hwnd)
        return 0
    if msg == WM_CLOSE:
        CLOSING[0] = True  # the main loop closes Godot first, then the host
        return 0
    if msg == WM_DESTROY:
        user32.PostQuitMessage(0)
        return 0
    return user32.DefWindowProcW(hwnd, msg, wparam, lparam)


CLOSING = [False]


_proc = WNDPROC(wnd_proc)


def create_host(x, y, w, h, activate=False):
    inst = kernel32.GetModuleHandleW(None)
    wc = WNDCLASSEXW(cbSize=ctypes.sizeof(WNDCLASSEXW), lpfnWndProc=_proc, hInstance=inst,
                     lpszClassName="LevelsmithLiveSpike", hCursor=user32.LoadCursorW(None, 32512))
    user32.RegisterClassExW(ctypes.byref(wc))
    hwnd = user32.CreateWindowExW(0, "LevelsmithLiveSpike", "Levelsmith live spike",
                                  WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, x, y, w, h, None, None, inst, None)
    # a tool's run never takes the foreground; the owner's run (--player) opens like any application
    user32.ShowWindow(hwnd, 5 if activate else SW_SHOWNOACTIVATE)  # SW_SHOW
    if activate:
        user32.SetForegroundWindow(hwnd)
    return hwnd


def pump():
    msg = wt.MSG()
    while user32.PeekMessageW(ctypes.byref(msg), None, 0, 0, PM_REMOVE):
        user32.TranslateMessage(ctypes.byref(msg))
        user32.DispatchMessageW(ctypes.byref(msg))


def viewport_screen_rect(host):
    rc = wt.RECT()
    user32.GetClientRect(host, ctypes.byref(rc))
    tb, sb, rp, dk = layout(host)
    pt = wt.POINT(sb, tb)
    user32.ClientToScreen(host, ctypes.byref(pt))
    return pt.x, pt.y, rc.right - sb - rp, rc.bottom - tb - dk


def find_window(pid):
    found = []

    def cb(hwnd, _):
        p = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(p))
        if p.value == pid:
            name = ctypes.create_unicode_buffer(64)
            user32.GetClassNameW(hwnd, name, 64)
            if name.value == "Engine":
                found.append(hwnd)
        return True

    user32.EnumWindows(WNDENUMPROC(cb), 0)
    return found[0] if found else None


def window_rect(hwnd):
    rc = wt.RECT()
    user32.GetWindowRect(hwnd, ctypes.byref(rc))
    return rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top


def capture(hwnd):
    _, _, w, h = window_rect(hwnd)
    hdc = user32.GetDC(hwnd)
    mem = gdi32.CreateCompatibleDC(hdc)
    bmp = gdi32.CreateCompatibleBitmap(hdc, w, h)
    old = gdi32.SelectObject(mem, bmp)
    ok = user32.PrintWindow(hwnd, mem, PW_RENDERFULLCONTENT)
    bih = BITMAPINFOHEADER(biSize=ctypes.sizeof(BITMAPINFOHEADER), biWidth=w, biHeight=-h, biPlanes=1, biBitCount=32)
    buf = ctypes.create_string_buffer(w * h * 4)
    gdi32.GetDIBits(mem, bmp, 0, h, buf, ctypes.byref(bih), 0)
    gdi32.SelectObject(mem, old)
    gdi32.DeleteObject(bmp)
    gdi32.DeleteDC(mem)
    user32.ReleaseDC(hwnd, hdc)
    return bool(ok), Image.frombuffer("RGBA", (w, h), buf.raw, "raw", "BGRA", 0, 1).convert("RGB")


def has_picture(im):
    return sum(ImageStat.Stat(im.resize((64, 36))).stddev) > 12


def composite(host, godot):
    """The host as the owner sees it: Godot's window drawn at its place over the host."""
    _, host_im = capture(host)
    hx, hy, _, _ = window_rect(host)
    gx, gy, _, _ = window_rect(godot)
    _, g_im = capture(godot)
    host_im.paste(g_im, (gx - hx, gy - hy))
    return host_im, g_im


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--godot", required=True)
    a.add_argument("--project", required=True)
    a.add_argument("--scene", required=True)
    a.add_argument("--out", required=True)
    a.add_argument("--viewport", default=None, help="WxH: size the host so its viewport has exactly this size")
    a.add_argument("--audio-driver", default=None,
                   help="Godot's audio driver; Dummy unless --player (what a tool launches is never heard)")
    a.add_argument("--limit", type=float, default=90)
    a.add_argument("--godot-arg", action="append", default=[],
                   help="extra argument for Godot, before the scene (write --godot-arg=--print-fps)")
    a.add_argument("--interactive", action="store_true",
                   help="no scripted checks: keep Godot over the viewport until the host window is closed")
    a.add_argument("--player", action="store_true",
                   help="launched by the owner: the game gets `-- --jouer`, so it is heard and takes the keyboard")
    args = a.parse_args()
    if args.audio_driver is None and not args.player:
        args.audio_driver = "Dummy"
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    try:
        ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    except Exception:
        pass
    r = {"steps": [], "checks": {}}

    def step(name, **kw):
        kw.update(name=name, t=round(time.monotonic() - t0, 3))
        r["steps"].append(kw)
        print(json.dumps(kw), flush=True)

    STATE["scene"] = args.scene
    if args.interactive:
        # a comfortable window on the owner's screen: 80 % of it, centred (pixels, the process is DPI aware)
        sw, sh = user32.GetSystemMetrics(0), user32.GetSystemMetrics(1)
        host = create_host(sw // 10, sh // 10, sw * 8 // 10, sh * 8 // 10, activate=args.player)
    else:
        host = create_host(100, 80, 1400, 860)
    STATE["scale"] = (user32.GetDpiForWindow(host) or 96) / 96
    hotkey = bool(user32.RegisterHotKey(host, HOTKEY_ID, MOD_SHIFT | MOD_NOREPEAT, VK_ESCAPE))
    if args.viewport:
        want_w, want_h = (int(v) for v in args.viewport.lower().split("x"))
        _, _, cur_w, cur_h = viewport_screen_rect(host)
        _, _, ww, wh = window_rect(host)
        user32.SetWindowPos(host, None, 0, 0, ww + want_w - cur_w, wh + want_h - cur_h,
                            SWP_NOZORDER | SWP_NOACTIVATE | 0x0002)  # SWP_NOMOVE
    t0 = time.monotonic()
    pump()
    vx, vy, vw, vh = viewport_screen_rect(host)
    cmd = [args.godot, "--path", args.project, "--wid", str(host), "--resolution", f"{vw}x{vh}"]
    if args.audio_driver:
        cmd += ["--audio-driver", args.audio_driver]
    cmd += args.godot_arg
    if args.interactive and "--print-fps" not in cmd:
        cmd.append("--print-fps")  # shown in the dock
    cmd.append(args.scene)
    if args.player:
        cmd += ["--", "--jouer"]
    log = open(out / "godot.log", "w", encoding="utf-8")
    proc = subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT)
    step("launched", pid=proc.pid, cmd=cmd[1:])
    godot, first_picture, phase, phase_t, fps_t = None, None, "wait", None, 0.0
    visible = True
    while args.interactive or time.monotonic() - t0 < args.limit:
        pump()
        if CLOSING[0]:
            step("host closed by the user")
            break
        if args.interactive and args.limit and time.monotonic() - t0 > args.limit and godot and not CLOSING[0]:
            step("time limit (interactive): closing the host as a user would")
            user32.PostMessageW(host, WM_CLOSE, 0, 0)
            args.limit = 0
        if proc.poll() is not None:
            step("godot exited", code=proc.returncode)
            break
        if godot is None:
            godot = find_window(proc.pid)
            if godot:
                style = user32.GetWindowLongPtrW(godot, GWL_STYLE) & 0xFFFFFFFF
                ex = user32.GetWindowLongPtrW(godot, GWL_EXSTYLE) & 0xFFFFFFFF
                owner = user32.GetWindow(godot, GW_OWNER)
                r["checks"].update(owner_is_host=owner == host, parent=user32.GetParent(godot) or 0,
                                   popup=bool(style & WS_POPUP), child=bool(style & WS_CHILD),
                                   taskbar_entry=bool(ex & WS_EX_APPWINDOW))
                step("window found", hwnd=godot, style=hex(style), exstyle=hex(ex), owner=owner or 0)
        if godot:
            # What the editor's EmbeddedProcess does on every update: keep the window over the viewport.
            vx, vy, vw, vh = viewport_screen_rect(host)
            user32.SetWindowPos(godot, None, vx, vy, vw, vh, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER)
            if visible and not user32.IsWindowVisible(godot):
                user32.ShowWindow(godot, SW_SHOWNA)
            if args.interactive:
                # who has the keyboard: shown in the dock, and every handover is logged in result.json
                fg = user32.GetForegroundWindow()
                kb = "game" if fg == godot else "levelsmith" if fg == host else "another application"
                if kb != STATE["keyboard"]:
                    STATE["keyboard"] = kb
                    step("keyboard", to=kb)
                    user32.InvalidateRect(host, None, True)
                if time.monotonic() - fps_t > 1:
                    # the last "Project FPS: 58 (17.24 mspf)" line Godot printed
                    fps_t = time.monotonic()
                    log.flush()
                    tail = (out / "godot.log").read_bytes()[-400:].decode("utf-8", "replace")
                    found = re.findall(r"Project FPS: (\d+) \(([\d.]+) mspf\)", tail)
                    if found and f"{found[-1][0]} fps ({found[-1][1]} ms)" != STATE["fps"]:
                        STATE["fps"] = f"{found[-1][0]} fps ({found[-1][1]} ms)"
                        user32.InvalidateRect(host, None, True)
                if first_picture is None:
                    ok, im = capture(godot)
                    if has_picture(im):
                        first_picture = time.monotonic() - t0
                        step("first picture", printwindow_ok=ok)
                        phase_t = time.monotonic()
                elif phase != "snapshot" and time.monotonic() - phase_t > 6:
                    comp, _ = composite(host, godot)
                    comp.save(out / "interactive.png")
                    phase = "snapshot"
            elif first_picture is None:
                ok, im = capture(godot)
                if has_picture(im):
                    first_picture = time.monotonic() - t0
                    step("first picture", printwindow_ok=ok)
                    phase, phase_t = "settle", time.monotonic()
            elif phase == "settle" and time.monotonic() - phase_t > 6:
                comp, g = composite(host, godot)
                comp.save(out / "1-embedded.png")
                g.save(out / "1-godot-alone.png")
                r["checks"]["rect_matches_viewport_1"] = window_rect(godot) == viewport_screen_rect(host)
                step("captured 1", godot_rect=window_rect(godot), viewport=viewport_screen_rect(host),
                     foreground_is_godot=user32.GetForegroundWindow() == godot)
                user32.SetWindowPos(host, None, 260, 140, 1560, 940, SWP_NOZORDER | SWP_NOACTIVATE)
                phase, phase_t = "moved", time.monotonic()
            elif phase == "moved" and time.monotonic() - phase_t > 2:
                comp, _ = composite(host, godot)
                comp.save(out / "2-moved-resized.png")
                r["checks"]["rect_matches_viewport_after_move"] = window_rect(godot) == viewport_screen_rect(host)
                step("captured 2", godot_rect=window_rect(godot), viewport=viewport_screen_rect(host))
                visible = False
                user32.ShowWindow(godot, SW_HIDE)
                phase, phase_t = "hidden", time.monotonic()
            elif phase == "hidden" and time.monotonic() - phase_t > 1:
                r["checks"]["hidden_when_board_shown"] = not user32.IsWindowVisible(godot)
                r["checks"]["alive_while_hidden"] = proc.poll() is None
                visible = True
                phase, phase_t = "shown", time.monotonic()
            elif phase == "shown" and time.monotonic() - phase_t > 1.5:
                ok, im = capture(godot)
                r["checks"]["picture_after_show"] = has_picture(im)
                step("closing")
                user32.PostMessageW(godot, WM_CLOSE, 0, 0)
                tc = time.monotonic()
                try:
                    proc.wait(timeout=20)
                    r["checks"]["closed_cleanly_s"] = round(time.monotonic() - tc, 2)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    r["checks"]["closed_cleanly_s"] = None
                break
        time.sleep(0.03)
    else:
        step("time limit")
    if proc.poll() is None and godot:
        user32.PostMessageW(godot, WM_CLOSE, 0, 0)
        try:
            proc.wait(timeout=10)
            step("godot closed")
        except subprocess.TimeoutExpired:
            pass
    if proc.poll() is None:
        proc.kill()
        step("godot killed")
    if hotkey:
        user32.UnregisterHotKey(host, HOTKEY_ID)
    r["first_picture_s"] = round(first_picture, 2) if first_picture else None
    (out / "result.json").write_text(json.dumps(r, indent=1), "utf-8")
    user32.DestroyWindow(host)
    print(json.dumps(r["checks"]))


if __name__ == "__main__":
    main()
