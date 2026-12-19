//! The game's frame rate, from the lines `--print-fps` writes.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// One reading: frames per second and the time of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fps {
    pub frames: u32,
    pub ms: f32,
}

/// The last reading in `text`: Godot prints `Project FPS: 58 (17.24 mspf)`
/// once a second.
pub fn parse_last(text: &str) -> Option<Fps> {
    text.lines().rev().find_map(|line| {
        let rest = line.trim().strip_prefix("Project FPS: ")?;
        let (frames, rest) = rest.split_once(" (")?;
        let ms = rest.strip_suffix(" mspf)")?;
        Some(Fps {
            frames: frames.trim().parse().ok()?,
            ms: ms.trim().parse().ok()?,
        })
    })
}

/// The last reading in the log at `path`, reading its end only.
pub fn last_fps(path: &Path) -> Option<Fps> {
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    let from = length.saturating_sub(1024);
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut tail = Vec::new();
    file.read_to_end(&mut tail).ok()?;
    parse_last(&String::from_utf8_lossy(&tail))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_line_counts() {
        let log = "Godot Engine v4.8.stable\nProject FPS: 25 (40.00 mspf)\nMETEO | moulin\nProject FPS: 58 (17.24 mspf)\nsomething else\n";
        assert_eq!(
            parse_last(log),
            Some(Fps {
                frames: 58,
                ms: 17.24
            })
        );
        assert_eq!(parse_last("Godot Engine v4.8.stable\n"), None);
        assert_eq!(parse_last("Project FPS: many (x mspf)"), None);
    }

    #[test]
    fn a_log_is_read_from_its_end() {
        let dir = std::env::temp_dir().join(format!("live-fps-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("godot.log");
        let mut text = "x".repeat(5000);
        text.push_str("\nProject FPS: 144 (6.94 mspf)\n");
        std::fs::write(&path, text).unwrap();
        assert_eq!(last_fps(&path).map(|fps| fps.frames), Some(144));
        assert_eq!(last_fps(&dir.join("missing.log")), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
