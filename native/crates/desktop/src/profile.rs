//! The profile: the one directory that holds everything the application
//! writes and reads back.
//!
//! Every file of the application's own resolves its path here, and nowhere
//! else: the interface state (`window.json`, see `store.rs`), the log
//! (`logs/desktop.log`) and the control server's discovery file with its
//! token (`control.json`), and the settings (`settings.json`) as they
//! arrive. A new file gets an accessor on [`Profile`]. That single place is
//! what lets `LEVELSMITH_PROFILE_DIR` move a whole instance (a test, a
//! capture) away from the owner's own state.
//!
//! Where the profile is comes from `control::discovery`, which `appctl`
//! reads too, so the app and its command line never disagree. Without the
//! variable, the profile is the platform's location for application state,
//! which is where the layout always lived. Test builds never fall back to it:
//! a unit or view test that does not name a profile has none, so it can
//! neither read the owner's layout nor overwrite it.

use control::discovery;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    root: PathBuf,
}

impl Profile {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The profile `LEVELSMITH_PROFILE_DIR` names, or else the platform's default.
    /// `variable` reads the environment, so tests can supply their own.
    pub fn resolve(variable: impl Fn(&str) -> Option<OsString>) -> Option<Self> {
        discovery::resolve_profile_with(None, variable).map(Self::new)
    }

    /// The profile `LEVELSMITH_PROFILE_DIR` names, made absolute so that a later
    /// change of working directory cannot move it.
    pub fn named(variable: impl Fn(&str) -> Option<OsString>) -> Option<Self> {
        discovery::named_profile_with(variable).map(Self::new)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The interface state: the window's frame, layout and open chats, and
    /// what other views remember (`store.rs`). The name predates the store;
    /// keeping it lets the store read the layout the first builds wrote.
    pub fn window_state(&self) -> PathBuf {
        self.root.join("window.json")
    }

    /// The application log.
    pub fn log(&self) -> PathBuf {
        self.root.join("logs").join("desktop.log")
    }

    /// The control server's discovery file: its endpoint and the per-launch
    /// token that authenticates every connection. Readable by the current
    /// user only, and removed when the application quits.
    pub fn control(&self) -> PathBuf {
        discovery::Discovery::path(&self.root)
    }
}

/// The profile of this process, resolved once from its environment. `None`
/// when no location could be found: the application then saves nothing.
pub fn current() -> Option<&'static Profile> {
    static CURRENT: OnceLock<Option<Profile>> = OnceLock::new();
    CURRENT
        .get_or_init(|| {
            let variable = |name: &str| std::env::var_os(name);
            if cfg!(test) {
                Profile::named(variable)
            } else {
                Profile::resolve(variable)
            }
        })
        .as_ref()
}

#[cfg(test)]
mod tests {
    use super::Profile;
    use control::discovery::PROFILE_VARIABLE;
    use std::collections::HashMap;
    use std::ffi::OsString;
    use std::path::PathBuf;

    fn environment(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let values: HashMap<String, OsString> = pairs
            .iter()
            .map(|(name, value)| (name.to_string(), OsString::from(value)))
            .collect();
        move |name| values.get(name).cloned()
    }

    #[test]
    fn the_variable_wins_over_the_default_location() {
        let root = std::env::temp_dir().join("profile-a");
        let profile = Profile::resolve(environment(&[
            (PROFILE_VARIABLE, root.to_str().unwrap()),
            ("APPDATA", "C:\\Users\\someone\\AppData\\Roaming"),
            ("HOME", "/home/someone"),
            ("XDG_STATE_HOME", "/home/someone/.state"),
        ]))
        .unwrap();
        assert_eq!(profile.root(), root);
        assert_eq!(profile.window_state(), root.join("window.json"));
        assert_eq!(profile.log(), root.join("logs").join("desktop.log"));
        assert_eq!(profile.control(), root.join("control.json"));
    }

    #[test]
    fn the_app_and_its_command_line_resolve_the_same_profile() {
        for pairs in [
            vec![(PROFILE_VARIABLE, "relative-profile")],
            vec![("APPDATA", "C:\\Users\\someone\\AppData\\Roaming")],
            vec![("HOME", "/home/someone"), ("XDG_STATE_HOME", "/tmp/state")],
            vec![],
        ] {
            assert_eq!(
                Profile::resolve(environment(&pairs)).map(|profile| profile.root().to_path_buf()),
                control::discovery::resolve_profile_with(None, environment(&pairs)),
                "{pairs:?}"
            );
        }
    }

    #[test]
    fn a_relative_profile_is_anchored_to_the_launch_directory() {
        let profile =
            Profile::named(environment(&[(PROFILE_VARIABLE, "relative-profile")])).unwrap();
        assert!(profile.root().is_absolute());
        assert_eq!(
            profile.root(),
            std::env::current_dir().unwrap().join("relative-profile")
        );
    }

    #[test]
    fn an_empty_variable_counts_as_unset() {
        assert_eq!(Profile::named(environment(&[(PROFILE_VARIABLE, "")])), None);
    }

    #[test]
    fn without_the_variable_the_layout_stays_where_it_always_was() {
        let (variables, expected) = if cfg!(target_os = "windows") {
            (
                vec![("APPDATA", "C:\\Users\\someone\\AppData\\Roaming")],
                PathBuf::from("C:\\Users\\someone\\AppData\\Roaming\\levelsmith"),
            )
        } else if cfg!(target_os = "macos") {
            (
                vec![("HOME", "/Users/someone")],
                PathBuf::from("/Users/someone/Library/Application Support/levelsmith"),
            )
        } else {
            (
                vec![("HOME", "/home/someone")],
                PathBuf::from("/home/someone/.local/state/levelsmith"),
            )
        };
        let profile = Profile::resolve(environment(&variables)).unwrap();
        assert_eq!(profile.root(), expected);
        assert_eq!(profile.window_state(), expected.join("window.json"));
    }

    #[test]
    fn no_location_at_all_gives_no_profile() {
        assert_eq!(Profile::resolve(environment(&[])), None);
    }

    #[test]
    fn test_builds_never_use_the_owners_profile() {
        // The test process inherits the owner's APPDATA or HOME; without the
        // variable, its profile must still be none.
        if std::env::var_os(PROFILE_VARIABLE).is_none() {
            assert_eq!(super::current(), None);
        }
    }
}
