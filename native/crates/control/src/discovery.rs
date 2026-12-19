//! How a client finds an instance: the discovery file `control.json` in the
//! instance's profile directory, and the profile directory itself.
//!
//! The server writes the file once it listens, readable by the current user
//! only, and removes it on a clean shutdown. It names the endpoint, the
//! per-launch token, the process and the app version. Whoever can read it
//! can control the app, which is why only its owner can.

use crate::protocol::PROTOCOL_VERSION;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

/// Name of the discovery file inside the profile directory.
pub const DISCOVERY_FILE: &str = "control.json";

/// Names the profile directory of an instance (`desktop/src/profile.rs`).
pub const PROFILE_VARIABLE: &str = "LEVELSMITH_PROFILE_DIR";
/// Overrides the agent server the app talks to (`desktop/src/runtime.rs`).
pub const AGENT_URL_VARIABLE: &str = "LEVELSMITH_AGENT_URL";
/// Password of the agent server `LEVELSMITH_AGENT_URL` names.
pub const AGENT_TOKEN_VARIABLE: &str = "LEVELSMITH_AGENT_TOKEN";
/// `1` opens the window without taking the keyboard (`desktop/src/main.rs`).
pub const BACKGROUND_VARIABLE: &str = "LEVELSMITH_BACKGROUND";

/// Directory name of the default profile, kept from the first native builds
/// so an existing layout still loads.
pub const DEFAULT_PROFILE_DIRECTORY: &str = "levelsmith";

/// The contents of `control.json`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Discovery {
    /// The protocol revision the server speaks.
    pub protocol: u32,
    /// The named pipe (`\\.\pipe\…`) or the Unix socket path.
    pub endpoint: String,
    /// The per-launch token every connection must present.
    pub token: String,
    /// The process that serves the endpoint.
    pub pid: u32,
    pub app_version: String,
}

impl fmt::Debug for Discovery {
    /// Never prints the token, so a log line cannot leak it.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Discovery")
            .field("protocol", &self.protocol)
            .field("endpoint", &self.endpoint)
            .field("token", &"<redacted>")
            .field("pid", &self.pid)
            .field("app_version", &self.app_version)
            .finish()
    }
}

/// Why a discovery file could not be read.
#[derive(Debug, thiserror::Error)]
pub enum DiscoveryError {
    #[error("no instance has announced itself in {directory}: {file} does not exist")]
    Missing { directory: PathBuf, file: PathBuf },
    #[error("{file} could not be read: {source}")]
    Unreadable { file: PathBuf, source: io::Error },
    #[error("{file} is not a discovery file: {reason}")]
    Malformed { file: PathBuf, reason: String },
}

impl Discovery {
    pub(crate) fn new(endpoint: String, token: String, app_version: String) -> Self {
        Self {
            protocol: PROTOCOL_VERSION,
            endpoint,
            token,
            pid: std::process::id(),
            app_version,
        }
    }

    /// The discovery file of a profile directory.
    pub fn path(directory: &Path) -> PathBuf {
        directory.join(DISCOVERY_FILE)
    }

    /// Reads the discovery file of a profile directory.
    pub fn read(directory: &Path) -> Result<Self, DiscoveryError> {
        let file = Self::path(directory);
        let text = std::fs::read_to_string(&file).map_err(|source| {
            if source.kind() == io::ErrorKind::NotFound {
                DiscoveryError::Missing {
                    directory: directory.to_path_buf(),
                    file: file.clone(),
                }
            } else {
                DiscoveryError::Unreadable {
                    file: file.clone(),
                    source,
                }
            }
        })?;
        let discovery: Self =
            serde_json::from_str(&text).map_err(|error| DiscoveryError::Malformed {
                file: file.clone(),
                reason: error.to_string(),
            })?;
        if discovery.token.is_empty() || discovery.endpoint.is_empty() {
            return Err(DiscoveryError::Malformed {
                file,
                reason: "the endpoint or the token is empty".into(),
            });
        }
        Ok(discovery)
    }

    /// Writes the file atomically, readable and writable by the current
    /// user only: a private temporary file renamed over the old one.
    pub(crate) fn write(&self, directory: &Path) -> io::Result<()> {
        std::fs::create_dir_all(directory)?;
        let file = Self::path(directory);
        let temporary = directory.join(format!(".{DISCOVERY_FILE}.{}", std::process::id()));
        let _ = std::fs::remove_file(&temporary);
        let mut text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        text.push('\n');
        if let Err(error) = crate::transport::write_private_file(&temporary, text.as_bytes()) {
            let _ = std::fs::remove_file(&temporary);
            return Err(error);
        }
        std::fs::rename(&temporary, &file).inspect_err(|_| {
            let _ = std::fs::remove_file(&temporary);
        })
    }

    /// Removes the file if it still announces this server, so a newer
    /// instance's file is left alone.
    pub(crate) fn remove_if_current(&self, directory: &Path) {
        if let Ok(current) = Self::read(directory)
            && tokens_match(&current.token, &self.token)
        {
            let _ = std::fs::remove_file(Self::path(directory));
        }
    }
}

/// A new random token: 32 bytes from the operating system, in hexadecimal.
pub(crate) fn new_token() -> io::Result<String> {
    random_hex(32)
}

/// `bytes` random bytes from the operating system, in hexadecimal.
pub(crate) fn random_hex(bytes: usize) -> io::Result<String> {
    let mut buffer = vec![0u8; bytes];
    getrandom::fill(&mut buffer).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(buffer.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Compares two tokens in time independent of where they differ.
pub(crate) fn tokens_match(given: &str, expected: &str) -> bool {
    let (given, expected) = (given.as_bytes(), expected.as_bytes());
    if given.len() != expected.len() {
        return false;
    }
    given
        .iter()
        .zip(expected)
        .fold(0u8, |difference, (a, b)| difference | (a ^ b))
        == 0
}

/// The profile directory a command addresses: the one given, or the one
/// `LEVELSMITH_PROFILE_DIR` names, or the app's default location. Made
/// absolute, so it means the same from any directory.
///
/// This is the one place a profile is resolved: the app (`desktop/src/profile.rs`)
/// and `appctl` both call it, so they always agree on where an instance lives.
pub fn resolve_profile(given: Option<&Path>) -> Option<PathBuf> {
    resolve_profile_with(given, |name| std::env::var_os(name))
}

/// [`resolve_profile`] with the environment supplied, for tests.
pub fn resolve_profile_with(
    given: Option<&Path>,
    variable: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let root = given
        .map(Path::to_path_buf)
        .filter(|path| !path.as_os_str().is_empty())
        .or_else(|| named_profile_with(&variable))
        .or_else(|| default_profile_with(&variable))?;
    Some(std::path::absolute(&root).unwrap_or(root))
}

/// The profile `LEVELSMITH_PROFILE_DIR` names, made absolute so a later change
/// of working directory cannot move it. An empty variable counts as unset.
pub fn named_profile_with(variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let root = PathBuf::from(variable(PROFILE_VARIABLE).filter(|value| !value.is_empty())?);
    Some(std::path::absolute(&root).unwrap_or(root))
}

/// The platform's location for the app's state, used when no profile is
/// named: `%APPDATA%` on Windows, `~/Library/Application Support` on macOS,
/// `$XDG_STATE_HOME` or `~/.local/state` elsewhere.
pub fn default_profile_with(variable: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |name: &str| variable(name).filter(|value| !value.is_empty());
    let base = if cfg!(target_os = "windows") {
        set("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        set("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    } else {
        set("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| set("HOME").map(|home| PathBuf::from(home).join(".local/state")))
    };
    base.map(|base| base.join(DEFAULT_PROFILE_DIRECTORY))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn environment(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> + use<> {
        let values: HashMap<String, OsString> = pairs
            .iter()
            .map(|(name, value)| (name.to_string(), OsString::from(value)))
            .collect();
        move |name| values.get(name).cloned()
    }

    #[test]
    fn writes_reads_and_removes_its_own_file_only() {
        let directory = tempfile::tempdir().unwrap();
        let profile = directory.path().join("profile");
        let discovery = Discovery::new("endpoint".into(), new_token().unwrap(), "1.2.3".into());
        discovery.write(&profile).unwrap();
        assert_eq!(Discovery::read(&profile).unwrap(), discovery);
        let names: Vec<_> = std::fs::read_dir(&profile)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, [DISCOVERY_FILE], "no temporary file is left");

        let newer = Discovery::new("other".into(), new_token().unwrap(), "1.2.3".into());
        newer.write(&profile).unwrap();
        discovery.remove_if_current(&profile);
        assert_eq!(Discovery::read(&profile).unwrap(), newer);
        newer.remove_if_current(&profile);
        assert!(matches!(
            Discovery::read(&profile),
            Err(DiscoveryError::Missing { .. })
        ));
    }

    #[test]
    fn a_malformed_file_says_so() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(Discovery::path(directory.path()), "{}").unwrap();
        assert!(matches!(
            Discovery::read(directory.path()),
            Err(DiscoveryError::Malformed { .. })
        ));
    }

    #[test]
    fn tokens_are_random_and_compared_whole() {
        let (a, b) = (new_token().unwrap(), new_token().unwrap());
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
        assert!(tokens_match(&a, &a.clone()));
        assert!(!tokens_match(&a, &b));
        assert!(!tokens_match(&a, &a[..63]));
        assert!(!tokens_match("", &a));
    }

    #[test]
    fn the_debug_form_hides_the_token() {
        let discovery = Discovery::new("pipe".into(), "secret-token".into(), "1".into());
        assert!(!format!("{discovery:?}").contains("secret-token"));
    }

    #[test]
    fn the_profile_comes_from_the_flag_then_the_variable_then_the_default() {
        let flag = std::env::temp_dir().join("flag-profile");
        let variable = std::env::temp_dir().join("variable-profile");
        let env = environment(&[
            (PROFILE_VARIABLE, variable.to_str().unwrap()),
            ("APPDATA", "C:\\Users\\someone\\AppData\\Roaming"),
            ("HOME", "/home/someone"),
        ]);
        assert_eq!(resolve_profile_with(Some(&flag), &env), Some(flag.clone()));
        assert_eq!(resolve_profile_with(None, &env), Some(variable));
        let default = resolve_profile_with(
            None,
            environment(&[
                ("APPDATA", "C:\\Users\\someone\\AppData\\Roaming"),
                ("HOME", "/home/someone"),
            ]),
        )
        .unwrap();
        assert!(default.ends_with(DEFAULT_PROFILE_DIRECTORY), "{default:?}");
        assert_eq!(resolve_profile_with(None, environment(&[])), None);
        let relative = resolve_profile_with(Some(Path::new("relative")), environment(&[])).unwrap();
        assert!(relative.is_absolute());
    }
}
