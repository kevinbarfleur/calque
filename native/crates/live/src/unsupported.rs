//! Other platforms: Live is not available yet; every start says so.

use crate::command::Launch;
use crate::fps::Fps;
use crate::{Hotkey, Keyboard, LiveError, ScreenRect, State};
use std::time::Duration;

pub struct Session(());

impl Session {
    pub fn start(_launch: &Launch, _host: isize) -> Result<Self, LiveError> {
        Err(LiveError::Unsupported)
    }
    pub fn pid(&self) -> u32 {
        0
    }
    pub fn window(&self) -> Option<isize> {
        None
    }
    pub fn found_after(&self) -> Option<Duration> {
        None
    }
    pub fn owned_by_host(&self) -> bool {
        false
    }
    pub fn poll(&mut self) -> State {
        State::Ended(None)
    }
    pub fn place(&mut self, _rect: ScreenRect) {}
    pub fn set_visible(&mut self, _visible: bool) {}
    pub fn is_visible(&self) -> bool {
        false
    }
    pub fn keyboard(&self) -> Keyboard {
        Keyboard::Elsewhere
    }
    pub fn focus_game(&self) -> bool {
        false
    }
    pub fn fps(&self) -> Option<Fps> {
        None
    }
    pub fn close(self, _wait: Duration) -> Option<i32> {
        None
    }
}

pub struct Handover(());

impl Handover {
    pub fn start(_host: isize, _on_key: impl Fn(Hotkey) + Send + 'static) -> Option<Self> {
        None
    }
    pub fn arm(&self, _on: bool) {}
}
