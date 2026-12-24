//! The command line of a game run in the window.

use std::path::PathBuf;

/// What to run and how.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    /// The program: a game exported by Godot, or the Godot editor.
    pub program: PathBuf,
    /// With the Godot editor: the folder holding `project.godot`.
    pub project: Option<PathBuf>,
    /// The viewport's size in pixels, the game's first window size.
    pub size: (u32, u32),
    /// Kévin's own launch is heard. Anything a tool launches is silent.
    pub audible: bool,
    /// Where the game's output goes; its frame rate is read from it.
    pub log: PathBuf,
    /// Where the level finds Calque to say where the player is (`godot/calque.gd`).
    pub link: Option<u16>,
    /// The rest of the command line, as the deposit wrote it: the engine's
    /// arguments, then `--`, then the game's own.
    pub extra: Vec<String>,
}

/// The game's arguments for `launch`, embedded in the host window `host`.
///
/// `--windowed` matters: a project that opens in full screen would otherwise
/// leave the host's viewport. `--print-fps` makes Godot print its frame rate
/// every second, which the host shows beside the game.
pub fn arguments(launch: &Launch, host: isize) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(project) = &launch.project {
        args.extend(["--path".to_string(), project.display().to_string()]);
    }
    args.extend([
        "--wid".to_string(),
        host.to_string(),
        "--windowed".to_string(),
        "--resolution".to_string(),
        format!("{}x{}", launch.size.0.max(1), launch.size.1.max(1)),
        "--print-fps".to_string(),
    ]);
    if !launch.audible {
        args.extend(["--audio-driver".to_string(), "Dummy".to_string()]);
    }
    args.extend(launch.extra.iter().cloned());
    if let Some(port) = launch.link {
        // The level's own arguments come after `--`, once.
        if !launch.extra.iter().any(|arg| arg == "--") {
            args.push("--".to_string());
        }
        args.extend(["--calque".to_string(), port.to_string()]);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launch() -> Launch {
        Launch {
            program: PathBuf::from(r"C:\niveaux\niveaux.exe"),
            project: None,
            size: (1452, 869),
            audible: true,
            log: PathBuf::from(r"C:\tmp\jeu.log"),
            link: None,
            extra: vec!["--".into(), "--lieu".into(), "aubepine".into()],
        }
    }

    #[test]
    fn an_exported_game_takes_the_deposit_s_arguments_last() {
        assert_eq!(
            arguments(&launch(), 4400270),
            [
                "--wid",
                "4400270",
                "--windowed",
                "--resolution",
                "1452x869",
                "--print-fps",
                "--",
                "--lieu",
                "aubepine",
            ]
        );
    }

    #[test]
    fn the_editor_takes_the_project_first() {
        let mut editor = launch();
        editor.project = Some(PathBuf::from("niveaux"));
        let args = arguments(&editor, 7);
        assert_eq!(&args[..2], ["--path", "niveaux"]);
    }

    #[test]
    fn a_tool_s_launch_is_silent() {
        let mut silent = launch();
        silent.audible = false;
        let args = arguments(&silent, 7);
        let driver = args.iter().position(|arg| arg == "--audio-driver").unwrap();
        assert_eq!(args[driver + 1], "Dummy");
        let end = args.iter().position(|arg| arg == "--").unwrap();
        assert!(driver < end, "the engine reads nothing after `--`");
        assert!(!arguments(&launch(), 7).iter().any(|arg| arg == "Dummy"));
    }

    #[test]
    fn the_link_is_the_level_s_own_argument() {
        let mut linked = launch();
        linked.link = Some(50123);
        assert!(arguments(&linked, 7).ends_with(&[
            "--".into(),
            "--lieu".into(),
            "aubepine".into(),
            "--calque".into(),
            "50123".into()
        ]));
        linked.extra.clear();
        let args = arguments(&linked, 7);
        assert!(args.ends_with(&["--".into(), "--calque".into(), "50123".into()]));
    }

    #[test]
    fn a_collapsed_viewport_still_asks_for_a_pixel() {
        let mut collapsed = launch();
        collapsed.size = (0, 0);
        assert!(arguments(&collapsed, 1).contains(&"1x1".to_string()));
    }
}
