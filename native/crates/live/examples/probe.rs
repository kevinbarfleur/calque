//! Runs a Live session in a bare host window and reports what happened, as
//! the spike did (`spikes/live-embed/host.py`), through this crate.
//!
//! ```text
//! probe <godot.exe> <project dir> <res://scene.tscn> <log file> [seconds]
//! ```
//!
//! Run it from a tool on the game project's private desktop (its
//! `experiences/outillage/godot-bureau` launcher): the host window opens
//! without activation and the game is silent. Prints one `key=value` line
//! per check.

#[cfg(windows)]
fn main() {
    use live::{Launch, ScreenRect, Session, State};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    unsafe extern "system" fn proc_(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
        unsafe { DefWindowProcW(w, m, a, b) }
    }
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("probe <godot.exe> <project dir> <res://scene.tscn> <log file> [seconds]");
        std::process::exit(2);
    }
    let seconds: f32 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(20.0);
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let class = wide("LevelsmithLiveProbe");
    let host = unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc_),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let host = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Levelsmith live probe").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            100,
            80,
            1400,
            860,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        ShowWindow(host, SW_SHOWNOACTIVATE);
        host
    };
    let viewport = || unsafe {
        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(host, &mut rc);
        let mut origin = POINT { x: 260, y: 44 };
        ClientToScreen(host, &mut origin);
        ScreenRect {
            x: origin.x,
            y: origin.y,
            width: rc.right - 260 - 320,
            height: rc.bottom - 44 - 200,
        }
    };
    let pump = || unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    };
    let rect = viewport();
    let launch = Launch {
        godot: args[1].clone().into(),
        project: args[2].clone().into(),
        scene: args[3].clone(),
        size: (rect.width as u32, rect.height as u32),
        audible: false,
        log: args[4].clone().into(),
        remote: None,
    };
    let t0 = Instant::now();
    let mut session = match Session::start(&launch, host as isize) {
        Ok(session) => session,
        Err(error) => {
            println!("start=failed {error}");
            std::process::exit(1);
        }
    };
    println!("pid={}", session.pid());
    let mut moved = false;
    let mut hidden_checked = false;
    while t0.elapsed().as_secs_f32() < seconds {
        pump();
        match session.poll() {
            State::Ended(code) => {
                println!("ended_early={code:?}");
                break;
            }
            State::Starting => {}
            State::Running => {
                session.place(viewport());
                let t = t0.elapsed().as_secs_f32();
                if !moved && t > seconds * 0.5 {
                    unsafe {
                        SetWindowPos(
                            host,
                            std::ptr::null_mut(),
                            260,
                            140,
                            1560,
                            940,
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        )
                    };
                    moved = true;
                } else if moved && !hidden_checked && t > seconds * 0.7 {
                    session.set_visible(false);
                    pump();
                    let hidden = unsafe { IsWindowVisible(session.window().unwrap() as HWND) == 0 };
                    session.set_visible(true);
                    println!("hidden_then_shown={hidden}");
                    hidden_checked = true;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    let placed = session.window().map(|w| unsafe {
        let mut rc: RECT = std::mem::zeroed();
        GetWindowRect(w as HWND, &mut rc);
        ScreenRect {
            x: rc.left,
            y: rc.top,
            width: rc.right - rc.left,
            height: rc.bottom - rc.top,
        }
    });
    println!(
        "window_found_after_ms={:?}",
        session.found_after().map(|d| d.as_millis())
    );
    println!("owned_by_host={}", session.owned_by_host());
    println!("follows_viewport_after_move={}", placed == Some(viewport()));
    println!("keyboard={}", session.keyboard().key());
    println!(
        "fps={:?}",
        session
            .fps()
            .map(|fps| format!("{} ({} ms)", fps.frames, fps.ms))
    );
    let closing = Instant::now();
    let code = session.close(live::CLOSE_WAIT);
    println!(
        "closed_in_ms={} code={code:?}",
        closing.elapsed().as_millis()
    );
    unsafe { DestroyWindow(host) };
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Live runs on Windows only for now");
}
