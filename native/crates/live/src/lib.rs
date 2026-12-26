//! A game made with Godot, running inside Calque's window.
//!
//! The game is started with `--wid <host window>`. On Windows, Godot 4.8 then
//! creates its main window as a borderless popup *owned* by the host, with
//! no taskbar entry, and leaves its placement to the host
//! (`DisplayServerWindows::_get_window_style`, `p_embed_child`). This crate
//! does what the Godot editor's `EmbeddedProcess` does with its running
//! game: it finds that window by process id and keeps it over the host's
//! viewport, hides it while another view shows, hands the keyboard over,
//! and closes the game.
//!
//! The game's window sits above the host's, so nothing the host draws can
//! cover it: the host's controls go around the game, never over it.
//!
//! # Who hears it
//!
//! [`Launch::audible`] is the player's own launch. Anything a tool or an agent
//! launches is silent (`--audio-driver Dummy`): his rule, kept in
//! `the-last-guest`'s `CLAUDE.md`.
//!
//! # Keyboard
//!
//! A click in the game gives it the keyboard and the mouse (the game
//! captures the pointer to look around). While the game has the keyboard,
//! three global hotkeys are the host's ([`Handover`]): Shift+Escape brings the
//! keyboard back, Ctrl+Tab does too and shows another view in the game's
//! place, and Ctrl+P takes a picture without leaving the game. The rest of
//! the time they belong to the other programs again. Escape alone stays the
//! game's.
//!
//! Every call is cheap and never blocks for long, so the host can call
//! [`Session::poll`] and [`Session::place`] on each frame or layout change.

mod command;
mod fps;
#[cfg(windows)]
mod windows;

pub use command::{Launch, arguments};
pub use fps::{Fps, last_fps};

use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

/// A rectangle in screen pixels (physical), as the host's viewport stands on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Where the keyboard is while a session lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyboard {
    /// The game's window has it: keys and mouse go to the game.
    Game,
    /// The host's window has it.
    Host,
    /// Another application has it.
    Elsewhere,
}

impl Keyboard {
    pub fn key(self) -> &'static str {
        match self {
            Self::Game => "game",
            Self::Host => "host",
            Self::Elsewhere => "elsewhere",
        }
    }
}

/// A key the host takes from the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hotkey {
    /// Shift+Escape: the keyboard comes back to the host.
    Return,
    /// Ctrl+Tab: it comes back too, and the host shows another view.
    Switch,
    /// Ctrl+P: the host takes a picture, and the game keeps the keyboard.
    Picture,
}

impl Hotkey {
    /// Whether this key brings the keyboard back to the host.
    pub fn leaves_the_game(self) -> bool {
        self != Self::Picture
    }
}

/// What a session is doing, as [`Session::poll`] finds it.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Godot runs; its window is not there yet.
    Starting,
    /// Its window is found and owned by the host.
    Running,
    /// Godot ended, with its exit code when it had one.
    Ended(Option<i32>),
}

/// Why a session could not start.
#[derive(Debug)]
pub enum LiveError {
    /// The program is not there.
    NoProgram(PathBuf),
    /// The platform cannot embed a window (only Windows can for now).
    Unsupported,
    /// Starting the process or its log failed.
    Io(std::io::Error),
}

impl fmt::Display for LiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoProgram(path) => write!(f, "le programme n'est pas là : {}", path.display()),
            Self::Unsupported => f.write_str("un niveau ne se joue dans Calque que sous Windows"),
            Self::Io(error) => write!(f, "le programme n'a pas pu démarrer : {error}"),
        }
    }
}

impl std::error::Error for LiveError {}

impl From<std::io::Error> for LiveError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// How long [`Session::close`] lets Godot close itself before ending it.
pub const CLOSE_WAIT: Duration = Duration::from_secs(5);

#[cfg(windows)]
pub use windows::{Handover, Session};

#[cfg(not(windows))]
mod unsupported;
#[cfg(not(windows))]
pub use unsupported::{Handover, Session};
