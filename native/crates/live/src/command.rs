//! Godot's command line for a Live session.

use std::path::PathBuf;

/// What to run and how.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    /// The Godot executable (the game's `engine.cfg`, `editor` key).
    pub godot: PathBuf,
    /// The Godot project's folder, the one holding `project.godot`.
    pub project: PathBuf,
    /// The scene to run, such as `res://ateliers/dedale/g-creux-des-verriers/Visiter.tscn`.
    pub scene: String,
    /// The viewport's size in pixels, Godot's first window size.
    pub size: (u32, u32),
    /// The owner's Play: heard, and the game knows it is played (`--jouer`).
    /// False for anything a tool or an agent launches: silent.
    pub audible: bool,
    /// Where Godot's output goes; its frame rate is read from it.
    pub log: PathBuf,
    /// The port of the game's remote (`--levelsmith-remote=<port>`), if any.
    pub remote: Option<u16>,
}

/// Godot's arguments for `launch`, embedded in the host window `host`.
///
/// `--print-fps` makes Godot print its frame rate every second, which the
/// host shows beside the game.
pub fn arguments(launch: &Launch, host: isize) -> Vec<String> {
    let mut args = vec![
        "--path".to_string(),
        launch.project.display().to_string(),
        "--wid".to_string(),
        host.to_string(),
        "--resolution".to_string(),
        format!("{}x{}", launch.size.0.max(1), launch.size.1.max(1)),
        "--print-fps".to_string(),
    ];
    if !launch.audible {
        args.extend(["--audio-driver".to_string(), "Dummy".to_string()]);
    }
    args.push(launch.scene.clone());
    // The game's own arguments come after `--`.
    let mut user = Vec::new();
    if launch.audible {
        user.push("--jouer".to_string());
    }
    if let Some(port) = launch.remote {
        user.push(format!("--levelsmith-remote={port}"));
    }
    if !user.is_empty() {
        args.push("--".to_string());
        args.extend(user);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launch(audible: bool) -> Launch {
        Launch {
            godot: PathBuf::from(r"C:\Godot\Godot.exe"),
            project: PathBuf::from(r"C:\game\godot"),
            scene: "res://ateliers/dedale/g-creux-des-verriers/Visiter.tscn".into(),
            size: (1452, 869),
            audible,
            log: PathBuf::from(r"C:\tmp\godot.log"),
            remote: None,
        }
    }

    #[test]
    fn the_remote_s_port_is_a_game_argument() {
        let mut silent = launch(false);
        silent.remote = Some(47901);
        let args = arguments(&silent, 1);
        assert_eq!(&args[args.len() - 2..], ["--", "--levelsmith-remote=47901"]);
        let mut played = launch(true);
        played.remote = Some(5);
        let args = arguments(&played, 1);
        assert_eq!(
            &args[args.len() - 3..],
            ["--", "--jouer", "--levelsmith-remote=5"]
        );
    }

    #[test]
    fn a_tool_s_launch_is_silent_and_never_played() {
        let args = arguments(&launch(false), 4400270);
        assert_eq!(
            args,
            [
                "--path",
                r"C:\game\godot",
                "--wid",
                "4400270",
                "--resolution",
                "1452x869",
                "--print-fps",
                "--audio-driver",
                "Dummy",
                "res://ateliers/dedale/g-creux-des-verriers/Visiter.tscn",
            ]
        );
        assert!(!args.iter().any(|arg| arg == "--jouer"));
    }

    #[test]
    fn the_owner_s_play_is_heard_and_played() {
        let args = arguments(&launch(true), 7);
        assert!(!args.iter().any(|arg| arg == "Dummy"));
        assert_eq!(&args[args.len() - 2..], ["--", "--jouer"]);
        // The scene comes before the user arguments.
        assert_eq!(
            args[args.len() - 3],
            "res://ateliers/dedale/g-creux-des-verriers/Visiter.tscn"
        );
    }

    #[test]
    fn a_collapsed_viewport_still_asks_for_a_pixel() {
        let mut collapsed = launch(false);
        collapsed.size = (0, 0);
        assert!(arguments(&collapsed, 1).contains(&"1x1".to_string()));
    }
}
