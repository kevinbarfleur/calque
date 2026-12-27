//! The Windows side: the Godot process, its owned window and the keyboard's hotkeys.

use crate::command::{Launch, arguments};
use crate::fps::{Fps, last_fps};
use crate::{Hotkey, Keyboard, LiveError, ScreenRect, State};
use std::cell::Cell;
use std::fs::File;
use std::os::windows::process::CommandExt as _;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, RECT};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_BREAKAWAY_OK,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey,
    UnregisterHotKey, VIRTUAL_KEY, VK_ESCAPE, VK_P, VK_TAB,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GetClassNameW, GetForegroundWindow, GetMessageW, GetSystemMetrics,
    GetWindow, GetWindowRect, GetWindowThreadProcessId, IsWindow, IsWindowVisible, MSG,
    PM_NOREMOVE, PeekMessageW, PostMessageW, PostThreadMessageW, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SW_HIDE, SW_SHOWNA, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOOWNERZORDER,
    SWP_NOZORDER, SetForegroundWindow, SetWindowPos, ShowWindowAsync, WM_APP, WM_CLOSE, WM_HOTKEY,
    WM_QUIT,
};

/// No console window for the Godot child.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// The class Godot gives its windows.
const GODOT_CLASS: &str = "Engine";

fn hwnd(raw: isize) -> HWND {
    raw as HWND
}

/// A running Live session: one Godot process and its window, owned by the host.
pub struct Session {
    child: Child,
    /// Ends Godot with the host, however the host ends.
    _job: Option<Job>,
    host: isize,
    /// Godot's main window, once found.
    window: Option<isize>,
    visible: bool,
    log: std::path::PathBuf,
    ended: Option<Option<i32>>,
    started: Instant,
    /// How long Godot took to show its window.
    found_after: Option<Duration>,
}

impl Session {
    /// Starts Godot on `launch`, embedded in the host window `host` (its raw HWND).
    pub fn start(launch: &Launch, host: isize) -> Result<Self, LiveError> {
        if !launch.program.is_file() {
            return Err(LiveError::NoProgram(launch.program.clone()));
        }
        if let Some(dir) = launch.log.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let log = File::create(&launch.log)?;
        let origin = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
            )
        };
        let mut command = Command::new(&launch.program);
        if let Some(folder) = launch.program.parent() {
            command.current_dir(folder);
        }
        let child = command
            .args(arguments(launch, host, origin))
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        let job = Job::holding(&child);
        Ok(Self {
            child,
            _job: job,
            host,
            window: None,
            visible: true,
            log: launch.log.clone(),
            ended: None,
            started: Instant::now(),
            found_after: None,
        })
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Godot's window, once it is there.
    pub fn window(&self) -> Option<isize> {
        self.window
    }

    /// How long Godot took to show its window, once it did.
    pub fn found_after(&self) -> Option<Duration> {
        self.found_after
    }

    /// Whether the host owns Godot's window, as `--wid` asks.
    pub fn owned_by_host(&self) -> bool {
        self.window.is_some_and(
            |window| unsafe { GetWindow(hwnd(window), GW_OWNER) } as isize == self.host,
        )
    }

    /// Looks at the process and its window.
    pub fn poll(&mut self) -> State {
        if let Some(code) = self.ended {
            return State::Ended(code);
        }
        if let Ok(Some(status)) = self.child.try_wait() {
            self.ended = Some(status.code());
            self.window = None;
            return State::Ended(status.code());
        }
        if let Some(window) = self.window
            && unsafe { IsWindow(hwnd(window)) } == 0
        {
            self.window = None;
        }
        if self.window.is_none() {
            self.window = find_window(self.child.id());
            if self.window.is_some() {
                self.found_after = Some(self.started.elapsed());
            }
        }
        if self.window.is_some() {
            State::Running
        } else {
            State::Starting
        }
    }

    /// Keeps Godot's window exactly over `rect`, shown when the session is
    /// visible. Never activates it. Cheap when nothing moved.
    ///
    /// Asked, not waited for: a level that loads for several seconds does not
    /// answer, and the host must not freeze with it.
    pub fn place(&mut self, rect: ScreenRect) {
        let Some(window) = self.window else { return };
        let window = hwnd(window);
        let mut now = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe { GetWindowRect(window, &mut now) };
        let current = ScreenRect {
            x: now.left,
            y: now.top,
            width: now.right - now.left,
            height: now.bottom - now.top,
        };
        if current != rect && rect.width > 0 && rect.height > 0 {
            unsafe {
                SetWindowPos(
                    window,
                    std::ptr::null_mut(),
                    rect.x,
                    rect.y,
                    rect.width,
                    rect.height,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS,
                )
            };
        }
        let shown = unsafe { IsWindowVisible(window) } != 0;
        if self.visible && !shown {
            unsafe { ShowWindowAsync(window, SW_SHOWNA) };
        }
    }

    /// Shows or hides the game, which keeps running: the viewport's other
    /// modes hide it, Live shows it again at once.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        if let Some(window) = self.window {
            unsafe { ShowWindowAsync(hwnd(window), if visible { SW_SHOWNA } else { SW_HIDE }) };
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Where the keyboard is.
    pub fn keyboard(&self) -> Keyboard {
        let foreground = unsafe { GetForegroundWindow() } as isize;
        if Some(foreground) == self.window {
            Keyboard::Game
        } else if foreground == self.host {
            Keyboard::Host
        } else {
            Keyboard::Elsewhere
        }
    }

    /// Gives the game the keyboard, as the owner's Play does. Windows
    /// refuses unless the host has the foreground.
    pub fn focus_game(&self) -> bool {
        self.window
            .is_some_and(|window| unsafe { SetForegroundWindow(hwnd(window)) } != 0)
    }

    /// The game's last frame rate.
    pub fn fps(&self) -> Option<Fps> {
        last_fps(&self.log)
    }

    /// Asks Godot to close, waits up to `wait`, then ends it. Its exit code
    /// when it closed by itself.
    pub fn close(mut self, wait: Duration) -> Option<i32> {
        self.shut(wait)
    }

    fn shut(&mut self, wait: Duration) -> Option<i32> {
        if let Some(code) = self.ended {
            return code;
        }
        if let Some(window) = self.window.or_else(|| find_window(self.child.id())) {
            unsafe { PostMessageW(hwnd(window), WM_CLOSE, 0, 0) };
        }
        let deadline = Instant::now() + wait;
        while Instant::now() < deadline {
            if let Ok(Some(status)) = self.child.try_wait() {
                self.ended = Some(status.code());
                return status.code();
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.ended = Some(None);
        None
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.shut(Duration::from_secs(2));
    }
}

/// A job object that ends its process when its last handle closes: when the
/// session drops, or when the host process ends in any way, crash included.
/// A session closes Godot gently first ([`Session::close`]); the job is the
/// net under it, so no game outlives Calque.
struct Job(HANDLE);

// The handle is only closed, from whichever thread drops the session.
unsafe impl Send for Job {}

impl Job {
    fn holding(child: &Child) -> Option<Self> {
        use std::os::windows::io::AsRawHandle as _;
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            // Godot 4.8 starts other programs with CREATE_BREAKAWAY_FROM_JOB, which
            // Windows refuses unless the job allows it: a game with a helper
            // program would not start here, and only here.
            limits.BasicLimitInformation.LimitFlags =
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
            let set = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ) != 0;
            if !set || AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE) == 0 {
                CloseHandle(job);
                return None;
            }
            Some(Self(job))
        }
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

/// The top-level window of class `Engine` that process `pid` made.
fn find_window(pid: u32) -> Option<isize> {
    struct Search {
        pid: u32,
        found: Option<isize>,
    }
    unsafe extern "system" fn each(window: HWND, data: LPARAM) -> i32 {
        let search = unsafe { &mut *(data as *mut Search) };
        let mut owner_pid = 0u32;
        unsafe { GetWindowThreadProcessId(window, &mut owner_pid) };
        if owner_pid != search.pid {
            return 1;
        }
        let mut name = [0u16; 64];
        let length = unsafe { GetClassNameW(window, name.as_mut_ptr(), name.len() as i32) };
        if String::from_utf16_lossy(&name[..length.max(0) as usize]) == GODOT_CLASS {
            search.found = Some(window as isize);
            return 0;
        }
        1
    }
    let mut search = Search { pid, found: None };
    unsafe { EnumWindows(Some(each), &mut search as *mut Search as LPARAM) };
    search.found
}

/// The keys the host takes. A hotkey's id is its place here.
const HOTKEYS: [(Hotkey, HOT_KEY_MODIFIERS, VIRTUAL_KEY); 3] = [
    (Hotkey::Return, MOD_SHIFT, VK_ESCAPE),
    (Hotkey::Switch, MOD_CONTROL, VK_TAB),
    (Hotkey::Picture, MOD_CONTROL, VK_P),
];
/// Asks the hotkeys' thread to take them (`wParam` 1) or give them back (0).
const ARM: u32 = WM_APP + 1;

/// Takes the [`Hotkey`]s while the game has the keyboard, and gives them
/// back to the other programs the rest of the time. A thread of its own
/// holds them and their message loop.
pub struct Handover {
    thread: u32,
    join: Option<JoinHandle<()>>,
    armed: Cell<bool>,
}

impl Handover {
    /// `on_key` runs on the hotkeys' thread, after the host took the
    /// foreground back if the key asks for it. Nothing is taken before
    /// [`Handover::arm`].
    pub fn start(host: isize, on_key: impl Fn(Hotkey) + Send + 'static) -> Option<Self> {
        let (ready, started) = mpsc::channel();
        let join = std::thread::Builder::new()
            .name("live-handover".into())
            .spawn(move || unsafe {
                let mut msg: MSG = std::mem::zeroed();
                // Makes the thread's message queue before anyone posts to it.
                PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
                let _ = ready.send(GetCurrentThreadId());
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    match msg.message {
                        ARM => take(msg.wParam != 0),
                        WM_HOTKEY => {
                            if let Some((hotkey, ..)) = HOTKEYS.get(msg.wParam) {
                                if hotkey.leaves_the_game() {
                                    SetForegroundWindow(hwnd(host));
                                }
                                on_key(*hotkey);
                            }
                        }
                        _ => {}
                    }
                }
                take(false);
            })
            .ok()?;
        let thread = started.recv_timeout(Duration::from_secs(2)).ok()?;
        Some(Self {
            thread,
            join: Some(join),
            armed: Cell::new(false),
        })
    }

    /// To call whenever the keyboard may have moved, with whether the game
    /// has it. Cheap when nothing changed.
    pub fn arm(&self, on: bool) {
        // A key still down from the host's own Ctrl+Tab would come back as
        // a new press: it has to go up first.
        if on == self.armed.get() || on && HOTKEYS.iter().any(|(_, _, key)| is_down(*key)) {
            return;
        }
        self.armed.set(on);
        unsafe { PostThreadMessageW(self.thread, ARM, on as usize, 0) };
    }
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key as i32) < 0 }
}

/// Runs on the hotkeys' thread: Windows ties them to it.
fn take(on: bool) {
    for (id, (hotkey, modifier, key)) in (0..).zip(HOTKEYS) {
        unsafe {
            if !on {
                UnregisterHotKey(std::ptr::null_mut(), id);
            } else if RegisterHotKey(
                std::ptr::null_mut(),
                id,
                modifier | MOD_NOREPEAT,
                key as u32,
            ) == 0
            {
                log::warn!("another program holds the key {hotkey:?}");
            }
        }
    }
}

impl Drop for Handover {
    fn drop(&mut self) {
        unsafe { PostThreadMessageW(self.thread, WM_QUIT, 0, 0) };
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}
