//! What the interface remembers locally: one small store of typed keys,
//! read anywhere, set anywhere, and observed per key (SH-36).
//!
//! Each key is declared once with its name, its default and a repair that
//! brings a stored value back into range or refuses it; a refused or
//! unreadable value reads as the default. The window's own keys are in
//! `state.rs`; a feature that needs to remember something declares its key
//! beside its code and lists it in `state::KEYS`.
//!
//! # Reading and writing
//!
//! - The file is read once, before the first paint, by [`init`]. A damaged
//!   file is set aside and the defaults are used; an older one is migrated
//!   (`document`).
//! - A change updates the store at once and marks it dirty. The first change
//!   starts a 250 ms delay; when it ends, every change since is written in
//!   one go, on the background executor, never on the interface thread.
//!   Changes made during that write are picked up by the same loop.
//! - A failed write is logged and its changes stay dirty: the next change,
//!   or the flush at quit, tries again.
//! - The window losing the focus writes at once, still in the background,
//!   and closing a window or quitting writes what is left before going on
//!   (SH-37).
//!
//! Without a profile (a test that names none) the store lives in memory and
//! never touches a file.

pub(crate) mod disk;
mod document;
#[cfg(test)]
pub mod tests;

#[cfg(test)]
pub use document::VERSION;

use crate::profile::Profile;
use disk::Disk;
use document::{Document, Origin};
use gpui_kit::{App, AsyncApp, Context, Global, Subscription};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// How long changes gather before they are written (SH-36).
pub const WRITE_DELAY: Duration = Duration::from_millis(250);

/// A key of the store: its name in the file, its default, and what is done
/// to a stored value before it is used.
pub struct Key<T: 'static> {
    pub name: &'static str,
    default: fn() -> T,
    repair: fn(T) -> Option<T>,
}

impl<T: Serialize + DeserializeOwned + 'static> Key<T> {
    /// A key whose stored values are used as they are.
    pub const fn new(name: &'static str, default: fn() -> T) -> Self {
        Self {
            name,
            default,
            repair: Some,
        }
    }

    /// The same key, with a repair that brings a stored value back into
    /// range or refuses it with `None`.
    pub const fn repaired(self, repair: fn(T) -> Option<T>) -> Self {
        Self { repair, ..self }
    }

    pub fn default_value(&self) -> T {
        (self.default)()
    }

    /// The value a stored entry stands for: the entry repaired, or the
    /// default when there is none or it is refused.
    pub fn read(&self, stored: Option<&Value>) -> T {
        stored
            .and_then(|value| T::deserialize(value).ok())
            .and_then(self.repair)
            .unwrap_or_else(self.default)
    }
}

/// A key seen without its type, so the store can check every declared key.
pub trait Declared: Sync {
    fn name(&self) -> &'static str;
    /// What this key makes of a stored entry.
    fn check(&self, stored: &Value) -> Checked;
}

/// What a key makes of a stored entry.
#[derive(Debug, PartialEq)]
pub enum Checked {
    /// It reads as stored; `300` for `300.0` is the same value.
    Sound,
    /// It reads as this instead.
    Repaired(Value),
    /// It cannot be read: the key reads its default.
    Refused,
}

impl<T: Serialize + DeserializeOwned + 'static> Declared for Key<T> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn check(&self, stored: &Value) -> Checked {
        let Ok(value) = T::deserialize(stored) else {
            return Checked::Refused;
        };
        let read = serde_json::to_value(&value).ok();
        match (self.repair)(value).and_then(|value| serde_json::to_value(value).ok()) {
            None => Checked::Refused,
            Some(repaired) if Some(&repaired) == read.as_ref() => Checked::Sound,
            Some(repaired) => Checked::Repaired(repaired),
        }
    }
}

/// The store, kept as a global of the application.
pub struct UiState {
    document: Document,
    /// Counts changes: the store holds this revision.
    revision: u64,
    /// The revision each key last changed at, for its observers.
    changed: HashMap<String, u64>,
    /// The revision the file is known to hold.
    saved: u64,
    /// Where the store is written; `None` keeps it in memory.
    disk: Option<Arc<Disk>>,
    /// The writer running now, by its number; a flush takes over by
    /// clearing it, and a writer that finds another number stops.
    writer: Option<u64>,
    writers: u64,
    /// The last write failed with this; logged once until a write succeeds.
    failure: Option<String>,
}

impl Global for UiState {}

impl Default for UiState {
    /// A store in memory only.
    fn default() -> Self {
        Self::with(Document::default(), None)
    }
}

impl UiState {
    fn with(document: Document, disk: Option<Arc<Disk>>) -> Self {
        Self {
            document,
            revision: 0,
            changed: HashMap::new(),
            saved: 0,
            disk,
            writer: None,
            writers: 0,
            failure: None,
        }
    }

    /// Reads the store kept at `path`, checking every key in `keys`. Never
    /// fails: what cannot be read is logged and replaced by the defaults.
    pub fn open(path: impl Into<std::path::PathBuf>, keys: &[&dyn Declared]) -> Self {
        let disk = Disk::new(path);
        let text = match disk.read() {
            Ok(text) => text,
            Err(error) => {
                // A file that exists but cannot be read is never overwritten.
                log::error!(
                    "the interface state at {} cannot be read ({error}); nothing will be saved",
                    disk.path().display()
                );
                return Self::default();
            }
        };
        let (document, origin) = Document::parse(text.as_deref());
        match &origin {
            Origin::Missing | Origin::Current => {}
            Origin::Migrated { from } => log::info!(
                "the interface state was migrated from version {from} to {}",
                document::VERSION
            ),
            Origin::Newer { version } => log::warn!(
                "the interface state was written by a newer version ({version}); \
                 the keys this version knows are read, the others are kept"
            ),
            Origin::Damaged(reason) => match disk.set_aside() {
                Ok(aside) => log::warn!(
                    "the interface state was damaged ({reason}); it was set aside as {} \
                     and the defaults are used",
                    aside.display()
                ),
                Err(error) => log::warn!(
                    "the interface state was damaged ({reason}) and could not be set aside \
                     ({error}); the defaults are used and will replace it"
                ),
            },
        }
        let mut state = Self::with(document, Some(Arc::new(disk)));
        let repaired = state.repair(keys);
        if !repaired.is_empty() {
            log::warn!("the interface state held values out of range, repaired: {repaired:?}");
        }
        // A damaged, migrated or repaired file is written again soon, so the
        // next launch reads a sound file of this version.
        if !repaired.is_empty() || matches!(origin, Origin::Migrated { .. } | Origin::Damaged(_)) {
            state.revision = 1;
        }
        state
    }

    /// Brings every declared key's entry into range, or drops it. Returns
    /// the keys that changed.
    fn repair(&mut self, keys: &[&dyn Declared]) -> Vec<&'static str> {
        let mut repaired = Vec::new();
        for key in keys {
            let Some(stored) = self.document.keys.get(key.name()) else {
                continue;
            };
            match key.check(stored) {
                Checked::Sound => continue,
                Checked::Repaired(value) => self.document.keys.insert(key.name().into(), value),
                Checked::Refused => self.document.keys.remove(key.name()),
            };
            repaired.push(key.name());
        }
        repaired
    }

    fn dirty(&self) -> bool {
        self.disk.is_some() && self.revision > self.saved
    }

    /// The raw entries, as the file will hold them.
    #[cfg(test)]
    pub fn entries(&self) -> &serde_json::Map<String, Value> {
        &self.document.keys
    }

    fn change(&mut self, name: &str, value: Option<Value>) -> bool {
        let current = self.document.keys.get(name);
        if current == value.as_ref() {
            return false;
        }
        match value {
            Some(value) => self.document.keys.insert(name.into(), value),
            None => self.document.keys.remove(name),
        };
        self.revision += 1;
        self.changed.insert(name.into(), self.revision);
        true
    }
}

/// Reads the store of `profile`, or keeps one in memory without a profile,
/// and arranges for it to be written when the application leaves.
pub fn init(profile: Option<&Profile>, keys: &[&dyn Declared], cx: &mut App) {
    let state = match profile {
        Some(profile) => UiState::open(profile.window_state(), keys),
        None => UiState::default(),
    };
    install(state, cx);
}

/// Makes `state` the application's store.
pub fn install(state: UiState, cx: &mut App) {
    let dirty = state.dirty();
    cx.set_global(state);
    if !cx.has_global::<Hooks>() {
        cx.set_global(Hooks);
        cx.on_app_quit(|cx| {
            flush(cx);
            async {}
        })
        .detach();
        cx.on_window_closed(|cx, _| flush(cx)).detach();
    }
    if dirty {
        schedule(WRITE_DELAY, cx);
    }
}

/// Marks the application whose store flushes when it leaves.
struct Hooks;

impl Global for Hooks {}

/// The value of `key` now.
pub fn get<T: Serialize + DeserializeOwned>(key: &Key<T>, cx: &App) -> T {
    match cx.try_global::<UiState>() {
        Some(state) => key.read(state.document.keys.get(key.name)),
        None => key.default_value(),
    }
}

/// Sets `key`, and writes it after the delay if it changed. Setting the
/// default keeps the entry, so a deliberate reset reaches the file.
pub fn set<T: Serialize + DeserializeOwned>(key: &Key<T>, value: T, cx: &mut App) {
    let value = match serde_json::to_value(value) {
        Ok(value) => value,
        Err(error) => {
            log::error!("`{}` cannot be stored: {error}", key.name);
            return;
        }
    };
    if cx.default_global::<UiState>().change(key.name, Some(value)) {
        schedule(WRITE_DELAY, cx);
    }
}

/// Forgets every key: each reads as its default from now on.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "no view resets the interface state yet; the settings will"
    )
)]
pub fn reset(cx: &mut App) {
    let state = cx.default_global::<UiState>();
    let names: Vec<String> = state.document.keys.keys().cloned().collect();
    let mut changed = false;
    for name in names {
        changed |= state.change(&name, None);
    }
    if changed {
        schedule(WRITE_DELAY, cx);
    }
}

/// Calls `on_change` with the new value each time `key` changes, and not
/// when another key does.
pub fn observe<T, V>(
    key: &'static Key<T>,
    cx: &mut Context<V>,
    mut on_change: impl FnMut(&mut V, T, &mut Context<V>) + 'static,
) -> Subscription
where
    T: Serialize + DeserializeOwned,
    V: 'static,
{
    let changed_at = |cx: &App| {
        cx.try_global::<UiState>()
            .and_then(|state| state.changed.get(key.name).copied())
    };
    let mut seen = changed_at(cx);
    cx.observe_global::<UiState>(move |view, cx| {
        let now = changed_at(cx);
        if now != seen {
            seen = now;
            let value = get(key, cx);
            on_change(view, value, cx);
        }
    })
}

/// Writes what has not been written yet, now and on this thread. For the
/// moments the application is leaving, when the write must be done before
/// it goes on.
pub fn flush(cx: &mut App) {
    let Some(state) = cx.try_global::<UiState>() else {
        return;
    };
    if !state.dirty() {
        return;
    }
    let (Some(disk), revision) = (state.disk.clone(), state.revision) else {
        return;
    };
    let text = state.document.to_text();
    let result = disk.write(revision, &text);
    let state = cx.global_mut::<UiState>();
    // A writer still waiting finds it has nothing left to do.
    state.writer = None;
    record(state, revision, result);
}

/// Starts writing at once, in the background: for the window losing the
/// focus, when the person may not come back.
pub fn save_now(cx: &mut App) {
    if cx.try_global::<UiState>().is_some_and(UiState::dirty) {
        cx.global_mut::<UiState>().writer = None;
        schedule(Duration::ZERO, cx);
    }
}

/// Starts a writer after `delay`, unless one is already waiting.
fn schedule(delay: Duration, cx: &mut App) {
    let state = cx.global_mut::<UiState>();
    if state.writer.is_some() || !state.dirty() {
        return;
    }
    state.writers += 1;
    let number = state.writers;
    state.writer = Some(number);
    cx.spawn(async move |cx| {
        if !delay.is_zero() {
            cx.background_executor().timer(delay).await;
        }
        write_loop(number, cx).await;
    })
    .detach();
}

/// Writes until nothing is dirty, gathering the changes that arrive during
/// each write for the next one.
async fn write_loop(number: u64, cx: &mut AsyncApp) {
    loop {
        // What to write is taken on the interface thread; the text is made
        // and written on the background executor.
        let next = cx.update(|cx| {
            let state = cx.try_global::<UiState>()?;
            if state.writer != Some(number) || !state.dirty() {
                return None;
            }
            Some((
                state.disk.clone()?,
                state.revision,
                state.document.keys.clone(),
                state.document.version,
            ))
        });
        let Some((disk, revision, keys, version)) = next else {
            break;
        };
        let result = cx
            .background_executor()
            .spawn(async move { disk.write(revision, &Document { keys, version }.to_text()) })
            .await;
        let again = cx.update(|cx| {
            let Some(state) = cx.try_global::<UiState>() else {
                return false;
            };
            if state.writer != Some(number) {
                return false;
            }
            let state = cx.global_mut::<UiState>();
            let written = result.is_ok();
            record(state, revision, result);
            // A failure waits for the next change or the flush.
            written && state.dirty()
        });
        if !again {
            break;
        }
        cx.background_executor().timer(WRITE_DELAY).await;
    }
    cx.update(|cx| {
        if let Some(state) = cx.try_global::<UiState>()
            && state.writer == Some(number)
        {
            cx.global_mut::<UiState>().writer = None;
        }
    });
}

fn record(state: &mut UiState, revision: u64, result: std::io::Result<()>) {
    match result {
        Ok(()) => {
            state.saved = state.saved.max(revision);
            state.failure = None;
        }
        Err(error) => {
            let error = error.to_string();
            if state.failure.as_ref() != Some(&error) {
                let path = state
                    .disk
                    .as_ref()
                    .map(|disk| disk.path().display().to_string());
                log::error!(
                    "the interface state could not be written to {}: {error}",
                    path.unwrap_or_default()
                );
                state.failure = Some(error);
            }
        }
    }
}
