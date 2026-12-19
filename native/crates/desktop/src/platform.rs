//! Whether this instance is isolated: the part of Hideout's platform helpers
//! (`platform/mod.rs`) that the shell needs today.
//!
//! An instance that `appctl launch --background` or a test starts works
//! beside a person who is using the same computer ([`is_isolated`]). The
//! toolkit's text fields and selectable text copy and paste through the
//! system clipboard, which belongs to that person, so an isolated
//! instance's control surface refuses the keys that would copy or paste
//! ([`isolated`], `crate::remote::input`, Hideout's task-305).
//!
//! Hideout's helpers also open addresses and files, keep a private
//! clipboard for the application's own copies, and hold the system's file
//! dialogs in an isolated instance. The shell does none of that yet; they
//! come with the first feature that copies, opens or asks for a file.

#[cfg(test)]
mod tests;

use gpui_kit::{App, Global};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

/// The systems whose conventions differ here: path case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Os {
    Windows,
    Mac,
    /// Linux and the other free desktops.
    Unix,
}

impl Os {
    /// The system this build runs on.
    pub(crate) const CURRENT: Os = if cfg!(windows) {
        Os::Windows
    } else if cfg!(target_os = "macos") {
        Os::Mac
    } else {
        Os::Unix
    };
}

/// Whether the instance keeps away from what belongs to the person at the
/// computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Platform {
    isolated: bool,
}

impl Global for Platform {}

impl Platform {
    /// A normal launch's: the person's own instance.
    pub(crate) fn system() -> Self {
        Self { isolated: false }
    }

    /// An isolated instance's.
    pub(crate) fn isolated() -> Self {
        Self { isolated: true }
    }

    /// The platform the environment calls for. Tests are always isolated.
    fn from_environment() -> Self {
        let variable = |name: &str| std::env::var_os(name);
        if cfg!(test) || is_isolated(variable, &std::env::temp_dir()) {
            Self::isolated()
        } else {
            Self::system()
        }
    }
}

/// Whether the process is an isolated instance: started in background mode
/// (`LEVELSMITH_BACKGROUND=1`, which `appctl launch --background` sets), or
/// on a profile that `LEVELSMITH_PROFILE_DIR` names inside the system's
/// temporary folder `temporary`, as the tests' profiles are. `variable`
/// reads the environment.
pub(crate) fn is_isolated(variable: impl Fn(&str) -> Option<OsString>, temporary: &Path) -> bool {
    let background =
        variable(crate::BACKGROUND_VARIABLE).and_then(|value| value.into_string().ok());
    if crate::opens_in_background(background.as_deref()) {
        return true;
    }
    variable(control::discovery::PROFILE_VARIABLE)
        .filter(|profile| !profile.is_empty())
        .map(PathBuf::from)
        .is_some_and(|profile| {
            let profile = std::path::absolute(&profile).unwrap_or(profile);
            within(&profile, temporary, Os::CURRENT)
        })
}

/// Whether `path` lies under `folder`. Windows compares names without case.
fn within(path: &Path, folder: &Path, os: Os) -> bool {
    let names = |path: &Path| -> Vec<String> {
        path.components()
            .filter(|component| !matches!(component, Component::CurDir))
            .map(|component| {
                let name = component.as_os_str().to_string_lossy();
                match os {
                    Os::Windows => name.to_lowercase(),
                    Os::Mac | Os::Unix => name.into_owned(),
                }
            })
            .collect()
    };
    let (path, folder) = (names(path), names(folder));
    !folder.is_empty() && path.len() > folder.len() && path.starts_with(&folder)
}

/// Installs the platform the instance follows, such as a normal launch's
/// in a test.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "Hideout's crash recovery installs its own; the tests use it"
    )
)]
pub(crate) fn install(platform: Platform, cx: &mut App) {
    cx.set_global(platform);
}

fn current(cx: &App) -> Platform {
    cx.try_global::<Platform>()
        .copied()
        .unwrap_or_else(starting)
}

/// Whether this instance keeps away from the system clipboard. The control
/// surface then refuses the keys that would copy or paste through the
/// toolkit, which knows only the system clipboard (`crate::remote::input`).
pub(crate) fn isolated(cx: &App) -> bool {
    current(cx).isolated
}

/// The platform of a process that installed none: the one its environment
/// calls for, read once.
fn starting() -> Platform {
    static STARTING: std::sync::OnceLock<Platform> = std::sync::OnceLock::new();
    *STARTING.get_or_init(Platform::from_environment)
}
