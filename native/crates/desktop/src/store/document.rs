//! The store's file: one JSON object holding a version and the keys.
//!
//! ```text
//! { "version": 2, "panes": ["ses_a", null], "pane_tabs": ["chat", "changes"],
//!   "split_ratio": 0.4, "window_frames": [...], ... }
//! ```
//!
//! The keys sit at the top level beside `version`, so a build from before the
//! version, which read `panes`, `focused`, `split_ratio` and `sidebar_width`
//! from this same object, still finds its layout. That older file, the same
//! object without `version`, is version 1.
//!
//! Reading never fails. Text that is not a JSON object, or a version that is
//! not a whole number, is damaged: the caller sets the file aside and starts
//! from the defaults. A file from a newer build keeps its version and its
//! keys: the keys this build knows are checked as they are read, the others
//! are written back untouched.

use serde_json::{Map, Value};

/// The version this build writes.
pub const VERSION: u64 = 2;

/// The key that holds the version; never a key of the store.
pub const VERSION_KEY: &str = "version";

/// Steps from each older version to the next: `MIGRATIONS[n - 1]` turns
/// version `n` into `n + 1`. Steps name keys literally, as they were then:
/// renaming a key later is a new step, never an edit of an old one.
const MIGRATIONS: [fn(&mut Map<String, Value>); (VERSION - 1) as usize] = [from_version_1];

/// Version 1 is the layout file of the first native builds. Version 2 keeps
/// its four keys as they were and adds its own beside them, so nothing moves.
fn from_version_1(_: &mut Map<String, Value>) {}

/// What reading a file found.
#[derive(Debug, PartialEq)]
pub enum Origin {
    /// No file: the defaults.
    Missing,
    /// A file of this version.
    Current,
    /// A file of an older version, brought up to this one.
    Migrated { from: u64 },
    /// A file of a newer build, read as far as this build understands it.
    Newer { version: u64 },
    /// Not a file of the store: the defaults, and why.
    Damaged(String),
}

/// The keys read from a file, and the version they will be written with.
#[derive(Debug, PartialEq)]
pub struct Document {
    pub keys: Map<String, Value>,
    pub version: u64,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            keys: Map::new(),
            version: VERSION,
        }
    }
}

impl Document {
    /// Reads a file's text. `None` is a missing file.
    pub fn parse(text: Option<&str>) -> (Self, Origin) {
        let Some(text) = text else {
            return (Self::default(), Origin::Missing);
        };
        let mut keys = match serde_json::from_str::<Value>(text) {
            Ok(Value::Object(keys)) => keys,
            Ok(other) => return damaged(format!("the file holds {}", kind(&other))),
            Err(error) => return damaged(format!("the file is not JSON: {error}")),
        };
        let version = match keys.remove(VERSION_KEY) {
            None => 1,
            Some(Value::Number(number)) => match number.as_u64() {
                Some(version) if version >= 1 => version,
                _ => return damaged(format!("the version {number} is not a version")),
            },
            Some(other) => return damaged(format!("the version is {}", kind(&other))),
        };
        if version > VERSION {
            return (Self { keys, version }, Origin::Newer { version });
        }
        for step in &MIGRATIONS[(version - 1) as usize..] {
            step(&mut keys);
        }
        let origin = if version == VERSION {
            Origin::Current
        } else {
            Origin::Migrated { from: version }
        };
        (
            Self {
                keys,
                version: VERSION,
            },
            origin,
        )
    }

    /// The file's text: the keys and the version, indented for a person
    /// reading the profile.
    pub fn to_text(&self) -> Vec<u8> {
        let mut object = self.keys.clone();
        object.insert(VERSION_KEY.into(), self.version.into());
        // A map of JSON values always serializes.
        serde_json::to_vec_pretty(&Value::Object(object)).unwrap_or_default()
    }
}

fn damaged(reason: String) -> (Document, Origin) {
    (Document::default(), Origin::Damaged(reason))
}

fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}
