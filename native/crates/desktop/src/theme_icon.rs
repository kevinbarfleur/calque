//! The icon follows Windows' theme (20 December 2026).
//!
//! The executable holds two icons (`build.rs`): resource 1 for the light theme
//! (dark tracing sheets, `branding/icon.svg`) and resource 2 for the dark
//! theme (light sheets, `branding/icon-dark-theme.svg`). Windows draws an
//! executable's icon as it is, whatever the theme: dark sheets vanished on a
//! dark taskbar. So the application gives each of its windows the icon of the
//! taskbar's theme (`SystemUsesLightTheme`), and points its own shortcuts
//! (Start menu, desktop, pinned to the taskbar) at the same icon; again
//! whenever the theme changes. An isolated instance (tests, agents) changes
//! its windows only, never the person's shortcuts.

use crate::shell::Shell;
use gpui_kit::{App, Window};
use std::sync::atomic::{AtomicU8, Ordering};

/// Which of the executable's two icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    /// The theme of `SystemUsesLightTheme`; light when Windows does not say
    /// (before the dark taskbar existed).
    pub fn from_system_uses_light(value: Option<u32>) -> Self {
        if value == Some(0) { Self::Dark } else { Self::Light }
    }

    /// Its resource id in the executable.
    pub fn resource(self) -> u16 {
        match self {
            Self::Light => 1,
            Self::Dark => 2,
        }
    }

    /// Its index in the executable, as a shortcut names it (`<name>.exe,1`).
    pub fn index(self) -> i32 {
        match self {
            Self::Light => 0,
            Self::Dark => 1,
        }
    }

    fn code(self) -> u8 {
        self.index() as u8 + 1
    }
}

/// The theme the shortcuts were last pointed at, by this process (0: not yet).
static SHORTCUTS: AtomicU8 = AtomicU8::new(0);

/// Gives every window of the application the icon of the taskbar's theme,
/// now and whenever the theme changes. Call once, before the first window.
pub fn install(cx: &mut App) {
    cx.observe_new::<Shell>(|_, window, cx| {
        if let Some(window) = window {
            follow(window, cx);
            window
                .observe_window_appearance(|window, cx| follow(window, cx))
                .detach();
        }
    })
    .detach();
}

fn follow(window: &mut Window, cx: &mut App) {
    let theme = Theme::from_system_uses_light(platform::system_uses_light());
    // After the window's first frame: given while the window was being built,
    // the icon did not hold.
    window.on_next_frame(move |window, _| match crate::remote::native::hwnd(window) {
        Some(hwnd) => match platform::set_window_icon(hwnd.0, theme) {
            Ok(()) => log::debug!("window {:#x} shows the {theme:?} theme's icon", hwnd.0),
            Err(error) => log::warn!("the window's icon could not follow the theme: {error}"),
        },
        None => log::warn!("the window's icon could not follow the theme: no platform window"),
    });
    if crate::platform::isolated(cx) || SHORTCUTS.swap(theme.code(), Ordering::Relaxed) == theme.code() {
        return;
    }
    // Shortcut files are read and saved through COM: off the window's thread.
    std::thread::Builder::new()
        .name("theme-icon".into())
        .spawn(move || match platform::point_shortcuts(theme) {
            Ok(changed) if !changed.is_empty() => {
                log::info!("shortcuts now show the {theme:?} theme's icon: {changed:?}")
            }
            Ok(_) => {}
            Err(error) => log::warn!("the shortcuts' icon could not follow the theme: {error:#}"),
        })
        .ok();
}

#[cfg(windows)]
mod platform {
    use super::Theme;
    use std::path::{Path, PathBuf};

    /// `SystemUsesLightTheme`: the theme of the taskbar and the Start menu.
    pub fn system_uses_light() -> Option<u32> {
        use windows_sys::Win32::Foundation::ERROR_SUCCESS;
        use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
        let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let name = wide("SystemUsesLightTheme");
        let mut value: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        // SAFETY: the strings are NUL-terminated and outlive the call; the
        // buffer is a u32 whose size is given.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&raw mut value).cast(),
                &mut size,
            )
        };
        (status == ERROR_SUCCESS).then_some(value)
    }

    /// Gives the window the executable's icon for `theme`, large and small.
    pub fn set_window_icon(hwnd: isize, theme: Theme) -> Result<(), String> {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_SHARED, LoadImageW, SM_CXICON, SM_CXSMICON,
            SM_CYICON, SM_CYSMICON, PostMessageW, WM_SETICON,
        };
        // SAFETY: the module is this executable; the resource id is one
        // build.rs compiled in; a shared icon is owned by the system and
        // stays valid while the module is loaded.
        unsafe {
            let module = GetModuleHandleW(std::ptr::null());
            for (which, width, height) in [(ICON_BIG, SM_CXICON, SM_CYICON), (ICON_SMALL, SM_CXSMICON, SM_CYSMICON)] {
                let icon = LoadImageW(
                    module,
                    theme.resource() as usize as *const u16,
                    IMAGE_ICON,
                    GetSystemMetrics(width),
                    GetSystemMetrics(height),
                    LR_SHARED,
                );
                // Posted, not sent: called while the window is being built,
                // a sent message reached it re-entrantly and was dropped.
                if icon.is_null() {
                    return Err(format!("resource {} is not an icon: {}", theme.resource(), std::io::Error::last_os_error()));
                }
                if PostMessageW(hwnd as _, WM_SETICON, which as usize, icon as isize) == 0 {
                    return Err(format!("WM_SETICON was not posted: {}", std::io::Error::last_os_error()));
                }
            }
        }
        Ok(())
    }

    /// Points the shortcuts to this executable at its icon for `theme`: the
    /// Start menu's, the desktop's and those pinned to the taskbar. Answers
    /// the shortcuts it changed.
    pub fn point_shortcuts(theme: Theme) -> anyhow::Result<Vec<PathBuf>> {
        point(&candidates()?, &std::env::current_exe()?, theme)
    }

    /// Points those of `links` that open `exe` at its icon for `theme`.
    pub fn point(links: &[PathBuf], exe: &Path, theme: Theme) -> anyhow::Result<Vec<PathBuf>> {
        use windows::Win32::System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
            IPersistFile, STGM_READWRITE,
        };
        use windows::Win32::UI::Shell::{IShellLinkW, SHCNE_UPDATEITEM, SHCNF_PATHW, SHChangeNotify, ShellLink};
        use windows::core::{HSTRING, Interface, PCWSTR};

        let mut changed = Vec::new();
        // SAFETY: COM is initialised on this thread for the calls below and
        // released after them; the buffers given to the shell link are sized.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let result = (|| -> anyhow::Result<()> {
                for link in links {
                    let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                    let file: IPersistFile = shell.cast()?;
                    let path = HSTRING::from(link.as_os_str());
                    if file.Load(&path, STGM_READWRITE).is_err() {
                        continue;
                    }
                    let mut target = [0u16; 1024];
                    shell.GetPath(&mut target, std::ptr::null_mut(), 0)?;
                    if !same_file(&from_wide(&target), exe) {
                        continue;
                    }
                    let mut icon = [0u16; 1024];
                    let mut index = 0;
                    shell.GetIconLocation(&mut icon, &mut index)?;
                    if same_file(&from_wide(&icon), exe) && index == theme.index() {
                        continue;
                    }
                    shell.SetIconLocation(&HSTRING::from(exe.as_os_str()), theme.index())?;
                    file.Save(PCWSTR::null(), true)?;
                    SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, Some(path.as_ptr().cast()), None);
                    changed.push(link.clone());
                }
                Ok(())
            })();
            CoUninitialize();
            result?;
        }
        Ok(changed)
    }

    /// Where the person's shortcuts to the application can be: named as
    /// the installer names them (`branding::display_name()`), or any pinned.
    fn candidates() -> anyhow::Result<Vec<PathBuf>> {
        use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs};
        let mut found = Vec::new();
        for folder in [&FOLDERID_Programs, &FOLDERID_Desktop] {
            if let Some(folder) = known_folder(folder) {
                found.push(folder.join(format!("{}.lnk", crate::branding::display_name())));
            }
        }
        if let Some(roaming) = std::env::var_os("APPDATA") {
            let pinned = Path::new(&roaming).join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar");
            if let Ok(entries) = std::fs::read_dir(pinned) {
                found.extend(
                    entries
                        .flatten()
                        .map(|entry| entry.path())
                        .filter(|path| path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("lnk"))),
                );
            }
        }
        Ok(found.into_iter().filter(|path| path.is_file()).collect())
    }

    fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
        use windows::Win32::System::Com::CoTaskMemFree;
        use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};
        // SAFETY: the returned string is read, then freed with the allocator
        // the shell used.
        unsafe {
            let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
            let folder = path.to_string().ok().map(PathBuf::from);
            CoTaskMemFree(Some(path.0 as *const _));
            folder
        }
    }

    fn same_file(a: &Path, b: &Path) -> bool {
        let normal = |path: &Path| std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        normal(a).as_os_str().eq_ignore_ascii_case(normal(b).as_os_str())
    }

    fn from_wide(buffer: &[u16]) -> PathBuf {
        let end = buffer.iter().position(|&unit| unit == 0).unwrap_or(buffer.len());
        PathBuf::from(String::from_utf16_lossy(&buffer[..end]))
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }
}

#[cfg(not(windows))]
mod platform {
    use super::Theme;

    pub fn system_uses_light() -> Option<u32> {
        None
    }

    pub fn set_window_icon(_: isize, _: Theme) -> Result<(), String> {
        Ok(())
    }

    pub fn point_shortcuts(_: Theme) -> anyhow::Result<Vec<std::path::PathBuf>> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::Theme;

    #[test]
    fn the_taskbar_theme_picks_the_icon() {
        assert_eq!(Theme::from_system_uses_light(Some(0)), Theme::Dark);
        assert_eq!(Theme::from_system_uses_light(Some(1)), Theme::Light);
        assert_eq!(Theme::from_system_uses_light(None), Theme::Light);
        assert_eq!((Theme::Light.resource(), Theme::Light.index()), (1, 0));
        assert_eq!((Theme::Dark.resource(), Theme::Dark.index()), (2, 1));
    }

    /// A shortcut to `exe` saved at `link`, with the icon `exe,0`.
    #[cfg(windows)]
    fn shortcut(link: &std::path::Path, exe: &std::path::Path) {
        use windows::Win32::System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile,
        };
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        use windows::core::{HSTRING, Interface};
        // SAFETY: COM on this test's thread; the strings outlive the calls.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            shell.SetPath(&HSTRING::from(exe.as_os_str())).unwrap();
            shell.SetIconLocation(&HSTRING::from(exe.as_os_str()), 0).unwrap();
            shell.cast::<IPersistFile>().unwrap().Save(&HSTRING::from(link.as_os_str()), true).unwrap();
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_shortcut_to_the_application_follows_the_theme_and_others_are_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        let exe = folder.path().join("App.exe");
        let other = folder.path().join("Other.exe");
        std::fs::write(&exe, b"").unwrap();
        std::fs::write(&other, b"").unwrap();
        let ours = folder.path().join("App.lnk");
        let theirs = folder.path().join("Other.lnk");
        shortcut(&ours, &exe);
        shortcut(&theirs, &other);
        let links = [ours.clone(), theirs.clone()];
        let changed = super::platform::point(&links, &exe, Theme::Dark).unwrap();
        assert_eq!(changed, [ours.clone()]);
        // Already pointed: nothing to save again.
        assert!(super::platform::point(&links, &exe, Theme::Dark).unwrap().is_empty());
        assert_eq!(super::platform::point(&links, &exe, Theme::Light).unwrap(), [ours]);
    }

    #[cfg(windows)]
    #[test]
    fn windows_says_its_taskbar_theme() {
        // Every Windows 10 and 11 has the value; it is 0 or 1.
        assert!(matches!(super::platform::system_uses_light(), Some(0 | 1)));
    }
}
