use super::{Os, Platform, is_isolated, within};
use std::ffi::{OsStr, OsString};
use std::path::Path;

// Isolated instances (Hideout's task-304).

fn environment(pairs: &[(&str, &OsStr)]) -> impl Fn(&str) -> Option<OsString> {
    let values: Vec<(String, OsString)> = pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_os_string()))
        .collect();
    move |name| {
        values
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, value)| value.clone())
    }
}

#[test]
fn background_mode_and_a_temporary_profile_make_an_isolated_instance() {
    use control::discovery::PROFILE_VARIABLE;
    let temporary = std::env::temp_dir();
    let inside = temporary.join("e2e-x1y2").join("profile");
    let elsewhere = Path::new(env!("CARGO_MANIFEST_DIR")).join("profile");
    let background = crate::BACKGROUND_VARIABLE;
    let isolated = |pairs: &[(&str, &OsStr)]| is_isolated(environment(pairs), &temporary);

    assert!(isolated(&[(background, OsStr::new("1"))]));
    assert!(isolated(&[(background, OsStr::new(" true "))]));
    assert!(isolated(&[(PROFILE_VARIABLE, inside.as_os_str())]));
    assert!(isolated(&[
        (background, OsStr::new("1")),
        (PROFILE_VARIABLE, elsewhere.as_os_str()),
    ]));

    // A normal launch keeps the system clipboard.
    assert!(!isolated(&[]));
    assert!(!isolated(&[(background, OsStr::new("0"))]));
    assert!(!isolated(&[(PROFILE_VARIABLE, elsewhere.as_os_str())]));
    assert!(!isolated(&[(PROFILE_VARIABLE, OsStr::new(""))]));
    // The temporary folder itself is no profile inside it.
    assert!(!isolated(&[(PROFILE_VARIABLE, temporary.as_os_str())]));
}

#[test]
fn a_folder_contains_only_the_paths_under_it() {
    let folder = Path::new("/tmp/runs");
    assert!(within(Path::new("/tmp/runs/a/profile"), folder, Os::Unix));
    assert!(!within(Path::new("/tmp/runs"), folder, Os::Unix));
    assert!(!within(
        Path::new("/tmp/runs-old/profile"),
        folder,
        Os::Unix
    ));
    assert!(!within(Path::new("/TMP/runs/a"), folder, Os::Unix));
    assert!(!within(Path::new("/home/ada/profile"), folder, Os::Unix));
    assert!(within(Path::new("/tmp/./runs/a"), folder, Os::Unix));
    if cfg!(windows) {
        let temporary = Path::new(r"C:\Users\Ada\AppData\Local\Temp");
        assert!(within(
            Path::new(r"c:\users\ada\appdata\local\temp\e2e-1\profile"),
            temporary,
            Os::Windows
        ));
        assert!(!within(
            Path::new(r"C:\Users\Ada\AppData\Local\Temporary\profile"),
            temporary,
            Os::Windows
        ));
    }
}

#[test]
fn tests_are_isolated_instances() {
    assert_eq!(Platform::from_environment(), Platform::isolated());
    assert_ne!(Platform::system(), Platform::isolated());
}
