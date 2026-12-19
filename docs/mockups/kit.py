"""Drawing kit for the mockups of the Levelsmith editor.

Every mockup is drawn at twice its logical size (like a 200 % display) with the dark colours of
`native/crates/ui/src/theme.rs` and the Geist fonts of `native/crates/ui/assets/fonts/`, so the owner can zoom in.
The kit only draws; the data comes from the game project and is passed in by `views.py`.
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
FONTS = HERE.parents[1] / "native" / "crates" / "ui" / "assets" / "fonts"
GAME = Path.home() / "Documents" / "GitHub" / "advanced-roguelike-prototype"
OUTPUT = Path.home() / "Documents" / "etudes-jeux" / "notre-jeu" / "levelsmith"
S = 2

W, H = 1600, 1000
TB, SB, RP, STATUS = 44, 268, 1232, 972

# Dark colours of Colors::dark.
SURFACE, RAISED, OVERLAY = (19, 19, 22), (27, 27, 30), (35, 35, 39)
SIDEBAR = (24, 24, 28)
TEXT, TEXT2, TEXT3 = (237, 237, 239), (168, 168, 176), (141, 141, 150)
WAITING, PROGRESS, SUCCESS, DANGER = (224, 177, 95), (127, 169, 230), (109, 191, 139), (232, 119, 110)
ADDED, REMOVED = (0, 212, 146), (255, 100, 103)
GROUND = (11, 11, 13)
INK_ON_LIGHT = (24, 24, 27)
SCRIM = (14, 14, 16, 220)


def white(a):
    return (255, 255, 255, round(255 * a))


def tint(color, a):
    return tuple(color[:3]) + (round(255 * a),)


HAIR, HOVER, SELECTED, PLATE, TRACK = white(.09), white(.06), white(.10), white(.07), white(.14)
_fonts = {}


def font(size, weight="Regular", mono=False):
    key = (size, weight, mono)
    if key not in _fonts:
        name = f"GeistMono-{weight if weight in ('Regular', 'Medium') else 'Medium'}.ttf" if mono else \
            f"Geist-{weight}.ttf"
        _fonts[key] = ImageFont.truetype(str(FONTS / name), round(size * S))
    return _fonts[key]


class Canvas:
    def __init__(self, w=W, h=H, ground=SURFACE):
        self.w, self.h = w, h
        self.img = Image.new("RGBA", (w * S, h * S), ground + (255,))
        self.draw = ImageDraw.Draw(self.img)

    # ------------------------------------------------------------ primitives
    def box(self, x, y, w, h, fill, r=0, outline=None, ow=1):
        if w <= 0 or h <= 0:
            return
        layer = Image.new("RGBA", (max(1, round(w * S)), max(1, round(h * S))), (0, 0, 0, 0))
        d = ImageDraw.Draw(layer)
        fill = None if fill is None else (fill if len(fill) == 4 else fill + (255,))
        if outline is not None and len(outline) == 3:
            outline = outline + (255,)
        d.rounded_rectangle((0, 0, layer.width - 1, layer.height - 1), r * S, fill=fill, outline=outline,
                            width=round(ow * S) if outline else 0)
        self.img.alpha_composite(layer, (round(x * S), round(y * S)))

    def hline(self, x, y, w, color=HAIR):
        self.box(x, y, w, 1, color)

    def vline(self, x, y, h, color=HAIR):
        self.box(x, y, 1, h, color)

    def dot(self, cx, cy, r, color):
        layer = Image.new("RGBA", (round(2 * r * S) + 2, round(2 * r * S) + 2), (0, 0, 0, 0))
        ImageDraw.Draw(layer).ellipse((1, 1, layer.width - 2, layer.height - 2),
                                      fill=color if len(color) == 4 else color + (255,))
        self.img.alpha_composite(layer, (round((cx - r) * S), round((cy - r) * S)))

    def ring(self, cx, cy, r, color, w=1.2):
        self.draw.ellipse(((cx - r) * S, (cy - r) * S, (cx + r) * S, (cy + r) * S), outline=color, width=round(w * S))

    def line(self, pts, color=TEXT2, w=1.4):
        self.draw.line([(x * S, y * S) for x, y in pts], fill=color, width=max(1, round(w * S)), joint="curve")

    def polygon(self, pts, fill=None, outline=None, w=1.2):
        layer = Image.new("RGBA", self.img.size, (0, 0, 0, 0))
        d = ImageDraw.Draw(layer)
        d.polygon([(x * S, y * S) for x, y in pts], fill=fill, outline=outline, width=round(w * S) if outline else 0)
        self.img.alpha_composite(layer)

    def width(self, t, size=13, weight="Regular", mono=False):
        return font(size, weight, mono).getlength(t) / S

    def text(self, x, y, t, size=13, color=TEXT, weight="Regular", mono=False, maxw=None, anchor="la"):
        f = font(size, weight, mono)
        if maxw is not None and f.getlength(t) / S > maxw:
            while t and f.getlength(t + "…") / S > maxw:
                t = t[:-1]
            t = t.rstrip() + "…"
        self.draw.text((x * S, y * S), t, font=f, fill=color, anchor=anchor)
        return f.getlength(t) / S

    def para(self, x, y, w, t, size=13, color=TEXT, weight="Regular", lh=1.45):
        words, line, yy = t.split(), "", y
        for word in words:
            trial = (line + " " + word).strip()
            if self.width(trial, size, weight) > w and line:
                self.text(x, yy, line, size, color, weight)
                yy += size * lh
                line = word
            else:
                line = trial
        if line:
            self.text(x, yy, line, size, color, weight)
            yy += size * lh
        return yy

    def chevron(self, x, y, down=True, color=TEXT3, size=4):
        pts = [(x - size, y - size / 2), (x, y + size / 2), (x + size, y - size / 2)] if down else \
              [(x - size / 2, y - size), (x + size / 2, y), (x - size / 2, y + size)]
        self.line(pts, color, 1.4)

    def check(self, x, y, color=SUCCESS, size=1.0):
        self.line([(x, y), (x + 4 * size, y + 4 * size), (x + 11 * size, y - 4 * size)], color, 1.7)

    def play(self, x, y, h=10, color=TEXT):
        self.polygon([(x, y), (x, y + h), (x + h * .85, y + h / 2)], fill=color + (255,) if len(color) == 3 else color)

    # ------------------------------------------------------------ controls
    def button(self, x, y, label, kind="plate", size=12.5, pad=10, h=26, icon=None, color=None):
        w = self.width(label, size, "Medium") + 2 * pad + (16 if icon else 0)
        if kind == "plate":
            self.box(x, y, w, h, PLATE, 6)
        elif kind == "primary":
            self.box(x, y, w, h, TEXT, 6)
        elif kind == "danger":
            self.box(x, y, w, h, tint(DANGER, .18), 6)
        tx = x + pad
        ink = INK_ON_LIGHT if kind == "primary" else (DANGER if kind == "danger" else TEXT)
        if icon == "play":
            self.play(tx, y + h / 2 - 5, 10, color or ink)
            tx += 16
        elif icon == "stop":
            self.box(tx, y + h / 2 - 4.5, 9, 9, color or TEXT2, 1.5)
            tx += 16
        elif icon == "dot":
            self.dot(tx + 4, y + h / 2, 3.5, color or SUCCESS)
            tx += 16
        self.text(tx, y + h / 2, label, size, ink, "Medium", anchor="lm")
        return w

    def chip(self, x, y, label, color=TEXT2, fill=PLATE, size=11.5, h=20, mono=False, dot_color=None):
        w = self.width(label, size, "Medium", mono) + 14 + (12 if dot_color else 0)
        self.box(x, y, w, h, fill, h / 2)
        tx = x + 7
        if dot_color:
            self.dot(tx + 3, y + h / 2, 3, dot_color)
            tx += 12
        self.text(tx, y + h / 2, label, size, color, "Medium", mono=mono, anchor="lm")
        return w

    def segmented(self, x, y, labels, selected, h=26, size=12.5):
        ws = [self.width(t, size, "Medium") + 22 for t in labels]
        self.box(x, y, sum(ws) + 4, h, PLATE, 7)
        cx = x + 2
        for i, (t, w) in enumerate(zip(labels, ws)):
            if i == selected:
                self.box(cx, y + 2, w, h - 4, white(.14), 5)
            self.text(cx + w / 2, y + h / 2, t, size, TEXT if i == selected else TEXT2, "Medium", anchor="mm")
            cx += w
        return sum(ws) + 4

    def seg_width(self, labels, size=12.5):
        return sum(self.width(t, size, "Medium") + 22 for t in labels) + 4

    def field(self, x, y, w, value, label=None, h=24, mono=True, color=TEXT, fill=None):
        self.box(x, y, w, h, fill or white(.05), 5)
        if label:
            self.text(x + 7, y + h / 2, label, 11, TEXT3, "Medium", anchor="lm")
        self.text(x + w - 8, y + h / 2, value, 12, color, mono=mono, anchor="rm")

    def select(self, x, y, w, value, h=26, size=12.5):
        self.box(x, y, w, h, PLATE, 6)
        self.text(x + 10, y + h / 2, value, size, TEXT, "Medium", anchor="lm", maxw=w - 30)
        self.chevron(x + w - 13, y + h / 2)

    def slider(self, x, y, w, frac, value):
        self.box(x, y + 10, w - 62, 4, TRACK, 2)
        self.box(x, y + 10, (w - 62) * frac, 4, white(.55), 2)
        self.dot(x + (w - 62) * frac, y + 12, 6, TEXT)
        self.field(x + w - 52, y, 52, value)

    def toggle(self, x, y, on=True):
        self.box(x, y, 26, 14, white(.55) if on else TRACK, 7)
        self.dot(x + (19 if on else 7), y + 7, 5, INK_ON_LIGHT if on else TEXT2)

    def search(self, x, y, w, placeholder, shortcut=None, h=28):
        self.box(x, y, w, h, white(.06), 7)
        self.ring(x + 14, y + h / 2 - 1, 4.5, TEXT3)
        self.line([(x + 17.5, y + h / 2 + 2.5), (x + 20.5, y + h / 2 + 5.5)], TEXT3, 1.3)
        self.text(x + 28, y + h / 2, placeholder, 12.5, TEXT3, anchor="lm")
        if shortcut:
            self.text(x + w - 10, y + h / 2, shortcut, 11, TEXT3, "Medium", anchor="rm")

    def scrim(self, x, y, w, h, r=7):
        self.box(x, y, w, h, SCRIM, r)

    # ------------------------------------------------------------ images
    def picture(self, path, w, h, fit="cover", box=None):
        """`box` crops first, as fractions (left, top, right, bottom) of the source image."""
        im = Image.open(path).convert("RGB")
        if box:
            l, t, r, b = box
            im = im.crop((round(l * im.width), round(t * im.height), round(r * im.width), round(b * im.height)))
        tw, th = round(w * S), round(h * S)
        scale = (min if fit == "contain" else max)(tw / im.width, th / im.height)
        im = im.resize((max(1, round(im.width * scale)), max(1, round(im.height * scale))), Image.LANCZOS)
        if fit == "cover":
            left, top = (im.width - tw) // 2, (im.height - th) // 2
            im = im.crop((left, top, left + tw, top + th))
        return im

    def paste(self, im, x, y, r=0):
        im = im.convert("RGBA")
        if r:
            mask = Image.new("L", im.size, 0)
            ImageDraw.Draw(mask).rounded_rectangle((0, 0, im.width - 1, im.height - 1), r * S, fill=255)
            im.putalpha(mask)
        self.img.alpha_composite(im, (round(x * S), round(y * S)))

    def image(self, path, x, y, w, h, fit="cover", r=0, box=None):
        im = self.picture(path, w, h, fit, box)
        if fit == "contain":
            x += (w - im.width / S) / 2
            y += (h - im.height / S) / 2
        self.paste(im, x, y, r)

    def save(self, path):
        path.parent.mkdir(parents=True, exist_ok=True)
        self.img.convert("RGB").save(path, optimize=True)


# ---------------------------------------------------------------- the shell of the editor
PROJECT_TREE = {
    "Zones": [("Carrière", "A"), ("Mine", "C"), ("Moutier", "D"), ("Pas de l'Arche", "F"), ("Creux des Verriers", "G")],
    "Places": [("Moulin de la Basse-Vive", "doux_fleurs"), ("Hameau du coteau", None), ("Méandre de la Vive", None),
               ("Balme des porteurs", None)],
    "Studies": [("V01 Tour de guet", "3"), ("V02 Moutier, lumière", "2"), ("V03 Verreries, braises", "1"),
                ("V04 Vires, vertige", "2"), ("V05 Hautecombe", "2"), ("V06 Moulin, pastorale", "13")],
    "Library": [("Styles", "5"), ("Archetypes", "3"), ("Flowers", "11"), ("Grounds", "7"), ("Covers", "4")],
}
GLYPH = {"Zones": "zone", "Places": "place", "Studies": "study", "Library": "lib"}
COUNTS = {"Zones": 5, "Places": 10, "Studies": 6, "Library": 5}


def tree_glyph(c, kind, x, y, color=TEXT2):
    if kind == "place":
        c.draw.rounded_rectangle((x * S, (y - 5) * S, (x + 10) * S, (y + 5) * S), 2 * S, outline=color,
                                 width=round(1.2 * S))
    elif kind == "zone":
        c.draw.polygon([(x * S, (y + 5) * S), ((x + 5) * S, (y - 5) * S), ((x + 10) * S, (y + 5) * S)],
                       outline=color, width=round(1.2 * S))
    elif kind == "study":
        c.ring(x + 5, y, 5, color)
    elif kind == "lib":
        c.box(x, y - 5, 4, 10, white(.35), 1)
        c.box(x + 6, y - 5, 4, 10, white(.35), 1)
    elif kind == "home":
        c.polygon([(x, y), (x + 5, y - 5), (x + 10, y), (x + 10, y + 5), (x, y + 5)], outline=color)


def sidebar(c, selected=None, attention=("V06 Moulin, pastorale",), working=(), sub=None,
            closed=(), extra_more=True):
    """The project tree. `selected` names a row; `sub` maps a row to its second line."""
    c.box(0, 0, SB, c.h, SIDEBAR)
    c.vline(SB, 0, STATUS)
    c.draw.rounded_rectangle((14 * S, 15 * S, 30 * S, 29 * S), 3 * S, outline=TEXT3, width=round(1.3 * S))
    c.vline(19.5, 15.5, 13, TEXT3 + (255,))
    c.text(42, 22, "Advanced Roguelike Prototype", 13, TEXT, "SemiBold", anchor="lm", maxw=180)
    c.chevron(232, 22)
    c.ring(251, 22, 5, TEXT3, 1.2)
    c.search(12, 50, SB - 24, "Places, entities, changes", "Ctrl K")
    y = 90
    sub = sub or {}
    # project home
    if selected == "Project":
        c.box(8, y, SB - 16, 28, SELECTED, 7)
    tree_glyph(c, "home", 24, y + 13)
    c.text(42, y + 14, "Project overview", 13, TEXT, "Medium" if selected == "Project" else "Regular", anchor="lm")
    y += 28
    # deliverables: what the agents handed over, newest first
    if selected == "Deliverables":
        c.box(8, y, SB - 16, 28, SELECTED, 7)
    c.box(24, y + 9, 10, 10, None, 2, outline=TEXT2, ow=1.2)
    c.line([(26.5, y + 14), (29, y + 16.5), (32, y + 11.5)], TEXT2, 1.2)
    c.text(42, y + 14, "Deliverables", 13, TEXT, "Medium" if selected == "Deliverables" else "Regular", anchor="lm")
    c.dot(SB - 36, y + 14, 3.5, WAITING)
    c.text(SB - 18, y + 14, "3", 11.5, TEXT3, anchor="rm")
    y += 34
    for group, rows in PROJECT_TREE.items():
        open_ = group not in closed
        c.chevron(20, y + 9, down=open_, size=3.5)
        c.text(30, y + 9, group.upper(), 10.5, TEXT3, "SemiBold", anchor="lm")
        c.text(SB - 16, y + 9, str(COUNTS[group]), 11, TEXT3, "Medium", anchor="rm")
        y += 24
        if not open_:
            y += 6
            continue
        for label, meta in rows:
            two = label in sub
            h = 44 if two else 28
            if label == selected:
                c.box(8, y, SB - 16, h, SELECTED, 7)
            tree_glyph(c, GLYPH[group], 24, y + 14)
            reserve = (c.width(meta, 11.5) + 30 if meta else 16) + (14 if label in attention or label in working else 0)
            c.text(42, y + 14, label, 13, TEXT, "Medium" if label == selected else "Regular", anchor="lm",
                   maxw=SB - 42 - reserve)
            if meta:
                c.text(SB - 18, y + 14, meta, 11.5, TEXT3, anchor="rm")
            mx = SB - 22 - (c.width(meta, 11.5) + 10 if meta else 0)
            if label in attention:
                c.dot(mx, y + 14, 3.5, WAITING)
            elif label in working:
                c.ring(mx, y + 14, 4.5, PROGRESS, 1.6)
                c.box(mx - 1, y + 9, 2, 3, PROGRESS)
            if two:
                c.text(42, y + 26, sub[label], 11.5, TEXT3, maxw=SB - 60)
            y += h
        if group == "Places" and extra_more:
            c.text(42, y + 13, "6 more", 12, TEXT3, anchor="lm")
            y += 26
        y += 6
    return y


def toolbar(c, title, style="doux_fleurs", rendering=False):
    c.hline(SB, TB - 1, c.w - SB)
    x = SB + 14
    for undo in (True, False):
        cx = x + 13
        c.draw.arc(((cx - 6) * S, 16 * S, (cx + 6) * S, 28 * S), 200 if undo else -20, 380 if undo else 160,
                   fill=TEXT2, width=round(1.4 * S))
        tip = (cx - 6, 22) if undo else (cx + 6, 22)
        c.line([(tip[0] - 3, tip[1] - 3), tip, (tip[0] + 3, tip[1] - 3)], TEXT2, 1.4)
        x += 30
    c.vline(x + 4, 13, 18)
    x += 16
    if rendering:
        x += c.button(x, 9, "Rendering 5 of 8", "plate", icon="dot", color=PROGRESS) + 6
    else:
        x += c.button(x, 9, "Render", "primary", icon="play") + 6
    x += c.button(x, 9, "Walk", icon="play", color=TEXT2) + 6
    x += c.button(x, 9, "Stop", icon="stop") + 14
    c.vline(x, 13, 18)
    x += 14
    if style:
        c.text(x, 22, "Style", 12, TEXT3, "Medium", anchor="lm")
        x += 38
        sw = c.width(style, 12.5, "Medium") + 34
        c.select(x, 9, sw, style)
        x += sw
    tx = max((SB + RP) / 2 + 150 - c.width(title, 13, "Medium") / 2, x + 24)
    c.text(tx, 22, title, 13, TEXT2, "Medium", anchor="lm", maxw=c.w - 140 - tx)
    for i, kind in enumerate(("min", "max", "close")):
        cx = c.w - 112 + i * 38
        if kind == "min":
            c.hline(cx - 5, 22, 10, TEXT2 + (255,))
        elif kind == "max":
            c.draw.rectangle(((cx - 5) * S, 17 * S, (cx + 5) * S, 27 * S), outline=TEXT2, width=round(1.2 * S))
        else:
            c.line([(cx - 5, 17), (cx + 5, 27)], TEXT2, 1.2)
            c.line([(cx - 5, 27), (cx + 5, 17)], TEXT2, 1.2)


def status(c, facts, right="Game repository 8a1a2d7, modified", live=True, follow=False):
    c.box(0, STATUS, c.w, c.h - STATUS, SIDEBAR)
    c.hline(0, STATUS, c.w)
    x, mid = 14, STATUS + 14
    for label, color in facts:
        if color:
            c.dot(x + 4, mid, 3.5, color)
            x += 14
        x += c.text(x, mid, label, 12, TEXT2, "Medium", anchor="lm") + 18
    c.toggle(x, mid - 7, live)
    x += 34
    x += c.text(x, mid, "Live updates", 12, TEXT2, "Medium", anchor="lm") + 14
    if follow:
        c.box(x - 6, STATUS + 3, c.width("Following Main", 12, "Medium") + 16, 22, tint(PROGRESS, .22), 6)
        c.text(x + 2, mid, "Following Main", 12, TEXT, "Medium", anchor="lm")
    else:
        c.button(x - 6, STATUS + 3, "Follow agent", size=12, pad=8, h=22)
    c.text(c.w - 14, mid, right, 12, TEXT3, "Medium", anchor="rm")


DEFAULT_FACTS = [("Service 127.0.0.1:47830", SUCCESS), ("Godot 4.8 stable", None),
                 ("Render 3 changes behind", WAITING), ("1 agent: Main", PROGRESS)]


def dock_tabs(c, y, tabs, active, x0=SB, x1=RP):
    c.hline(x0, y, x1 - x0)
    c.box(x0 + 1, y + 1, x1 - x0 - 1, STATUS - y - 1, SURFACE)
    x = x0 + 12
    for t, n in tabs:
        label = f"{t}  {n}" if n is not None else t
        w = c.width(label, 12.5, "Medium") + 20
        if t == active:
            c.box(x, y + 8, w, 26, SELECTED, 6)
        c.text(x + 10, y + 21, t, 12.5, TEXT if t == active else TEXT2, "Medium", anchor="lm")
        if n is not None:
            c.text(x + 10 + c.width(t + "  ", 12.5, "Medium"), y + 21, str(n), 12.5, TEXT3, "Medium", anchor="lm")
        x += w + 4
    c.text(x1 - 16, y + 21, "Hide", 12.5, TEXT2, "Medium", anchor="rm")


DOCK_TABS = [("Activity", 40), ("Changes", 11), ("Runs", 13), ("Walks", 3), ("Jobs", 0), ("Verdicts", 0),
             ("Cost", None), ("Log", None)]


def filters(c, x, y, items, active=0):
    for i, (t, n) in enumerate(items):
        label = f"{t} {n}" if n is not None else t
        w = c.chip(x, y, label, TEXT if i == active else TEXT2, white(.12) if i == active else white(.05), 11.5, 22)
        x += w + 6
    return x


def right_panel(c, y0=TB):
    c.box(RP + 1, y0, c.w - RP - 1, STATUS - y0, SURFACE)
    c.vline(RP, y0, STATUS - y0)
    return RP + 14, c.w - RP - 28


ENTITY_GROUPS = [
    ("Buildings", [("Le moulin de la Basse-Vive", "moulin", None), ("Le logis de la ferme", "logis", None),
                   ("La grange", "grange", None), ("Le fournil", "fournil", None)]),
    ("Trees", [("Le vieux noyer", "noyer", "c5 Main"), ("Saule de la mare", "saule-1", "c6 Main"),
               ("Saule de la mare", "saule-2", "c6 Main"), ("Pommier du verger 1", "verger-1", None)]),
    ("Hedges", [("Haie du nord", "haie-nord", "c6 Main"), ("Haie du sud", "haie-sud", "c1 Main"),
                ("Haie de l'ouest", "haie-ouest", "c1 Main")]),
    ("Water", [("La mare de la ferme", "mare", "c2 Main")]),
    ("Relief", [("Colline lointaine 1", "colline-1", None)]),
    ("Paths", [("Chemin de la butte", "chemin-de-la-butte", None)]),
    ("Effects", [("La fumée du logis", "fumee-du-logis", "c3 Main")]),
]
GROUP_SIZE = {"Buildings": 4, "Trees": 9, "Hedges": 3, "Water": 1, "Relief": 3, "Paths": 1, "Effects": 1}


def outliner(c, x0, pw, y, selected=(), open_groups=("Buildings", "Trees"), marked=(), max_y=None, tab="Outliner",
             critics=0):
    c.text(x0, y + 22, "Outliner", 13, TEXT if tab == "Outliner" else TEXT3, "SemiBold", anchor="lm")
    c.text(x0 + 72, y + 22, f"Critics  {critics}", 12.5, TEXT if tab == "Critics" else TEXT3, "Medium", anchor="lm")
    c.search(x0, y + 40, pw - 76, "Search entities", h=26)
    c.box(x0 + pw - 70, y + 40, 70, 26, PLATE, 6)
    c.text(x0 + pw - 60, y + 53, "By kind", 12, TEXT, "Medium", anchor="lm")
    c.text(x0, y + 82, "v06_moulin_pastorale.scene.json · 22 entities · rev_7873a68a", 11.5, TEXT3, maxw=pw)
    y += 96
    for group, rows in ENTITY_GROUPS:
        if max_y and y > max_y:
            break
        open_ = group in open_groups
        c.chevron(x0 + 4, y + 12, down=open_, size=3.5)
        c.text(x0 + 14, y + 12, group, 12.5, TEXT2, "Medium", anchor="lm")
        c.text(x0 + 14 + c.width(group, 12.5, "Medium") + 8, y + 12, str(GROUP_SIZE[group]), 11.5, TEXT3,
               anchor="lm")
        y += 24
        if not open_:
            continue
        for label, ident, author in rows:
            if ident in selected:
                c.box(RP + 8, y, c.w - RP - 16, 24, SELECTED, 6)
            if ident in marked:
                c.box(RP + 8, y, 3, 24, ADDED, 1)
            gx = x0 + 14
            c.draw.rounded_rectangle((gx * S, (y + 7) * S, (gx + 9) * S, (y + 16) * S), 2 * S, outline=TEXT3,
                                     width=round(1.1 * S))
            lw = c.text(gx + 16, y + 12, label, 12.5, TEXT, "Medium" if ident in selected else "Regular",
                        anchor="lm", maxw=170)
            c.text(gx + 16 + lw + 7, y + 12, "#" + ident, 11.5, TEXT3, mono=True, anchor="lm",
                   maxw=pw - lw - 110)
            if author:
                c.text(c.w - 44, y + 12, author, 11, TEXT3, "Medium", anchor="rm")
            c.draw.ellipse(((c.w - 34) * S, (y + 8) * S, (c.w - 22) * S, (y + 16) * S), outline=TEXT3,
                           width=round(1.1 * S))
            c.dot(c.w - 28, y + 12, 1.6, TEXT3)
            y += 24
        more = GROUP_SIZE[group] - len(rows)
        if more > 0:
            c.text(x0 + 30, y + 10, f"{more} more", 11.5, TEXT3, anchor="lm")
            y += 22
    return y


def viewport_frame(c, x, y, w, h):
    c.box(x, y, w, h, GROUND)


def board_pickers(c, vx, vy, vw, view="Arrival", light="Late afternoon", run="Run 13 of 13", mode=0,
                  compare="Compare with run 12"):
    x = vx + 10
    w = 20 + c.width(view, 12.5, "Medium") + 26 + c.width(light, 12.5, "Medium") + 26 + \
        c.width(run, 12.5, "Medium") + 22
    c.scrim(x, vy + 10, w, 28)
    tx = x + 10
    for i, label in enumerate((view, light, run)):
        tx += c.text(tx, vy + 24, label, 12.5, TEXT if i < 2 else TEXT2, "Medium", anchor="lm") + 6
        c.chevron(tx + 4, vy + 24)
        tx += 18
    seg = ["Board", "Live", "Map"]
    sw = c.seg_width(seg)
    sx = vx + vw / 2 - sw / 2
    c.box(sx - 3, vy + 8, sw + 6, 32, SCRIM, 9)
    c.segmented(sx, vy + 11, seg, mode)
    if compare:
        cw = c.width(compare, 12.5, "Medium") + 40
        c.scrim(vx + vw - cw - 10, vy + 10, cw, 28)
        c.text(vx + vw - cw, vy + 24, compare, 12.5, TEXT, "Medium", anchor="lm")
        c.chevron(vx + vw - 24, vy + 24)


def composer(c, x, y, w, placeholder="Ask Main to change this place, or mention an entity with @", mention="@noyer"):
    c.box(x, y, w, 42, (27, 27, 30, 238), 12)
    c.text(x + 16, y + 21, placeholder, 13, TEXT3, anchor="lm", maxw=w - 200)
    if mention:
        c.chip(x + w - 60 - c.width(mention, 12, "Medium"), y + 11, mention, TEXT, white(.10), 12, 20)
    c.box(x + w - 36, y + 7, 28, 28, TEXT, 14)
    c.line([(x + w - 22, y + 27), (x + w - 22, y + 15)], INK_ON_LIGHT, 1.6)
    c.line([(x + w - 27, y + 20), (x + w - 22, y + 15), (x + w - 17, y + 20)], INK_ON_LIGHT, 1.6)


def bracket(c, x0, y0, x1, y1, label=None, ident=None, color=TEXT):
    for ax, ay, dx, dy in [(x0, y0, 1, 1), (x1, y0, -1, 1), (x0, y1, 1, -1), (x1, y1, -1, -1)]:
        c.line([(ax + 16 * dx, ay), (ax, ay), (ax, ay + 16 * dy)], color, 1.6)
    if label:
        tw = c.width(label + "  " + (("#" + ident) if ident else ""), 12, "Medium") + 16
        c.box(x0, y1 + 6, tw, 22, SCRIM, 6)
        c.text(x0 + 8, y1 + 17, label, 12, TEXT, "Medium", anchor="lm")
        if ident:
            c.text(x0 + 8 + c.width(label + "  ", 12, "Medium"), y1 + 17, "#" + ident, 11.5, TEXT3, mono=True,
                   anchor="lm")
