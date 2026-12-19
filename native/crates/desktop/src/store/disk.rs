//! The store's file on the disk: written whole or not at all, and never
//! older than what is already there.
//!
//! A write goes to a temporary file beside the target, is flushed to the
//! disk, then renamed over the target, so a crash or a full disk leaves the
//! previous file whole. Writes are numbered by the store's revision and
//! taken one at a time: a write from the background that finishes after the
//! flush at quit cannot put an older state back.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

pub struct Disk {
    path: PathBuf,
    /// The revision the file holds, under the lock every write takes.
    written: Mutex<u64>,
}

impl Disk {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            written: Mutex::new(0),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The file's text, `None` when there is no file. Another failure to
    /// read is an error: the store then keeps away from the file.
    pub fn read(&self) -> std::io::Result<Option<String>> {
        match std::fs::read(&self.path) {
            // Bytes that are not text are a damaged file, which parsing reports.
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Writes `text` as `revision`, unless the file already holds that
    /// revision or a newer one.
    pub fn write(&self, revision: u64, text: &[u8]) -> std::io::Result<()> {
        let mut written = self.written.lock().unwrap_or_else(PoisonError::into_inner);
        if revision <= *written {
            return Ok(());
        }
        replace(&self.path, text)?;
        *written = revision;
        Ok(())
    }

    /// Moves a damaged file out of the way, keeping it beside the new one
    /// for whoever wants to know what it held. Returns where it went.
    pub fn set_aside(&self) -> std::io::Result<PathBuf> {
        let aside = sibling(&self.path, "damaged");
        std::fs::rename(&self.path, &aside)?;
        Ok(aside)
    }
}

/// `window.json` gives `window.json.<suffix>`.
fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".");
    name.push(suffix);
    path.with_file_name(name)
}

/// Replaces the file at `path` with `text` through a temporary file.
fn replace(path: &Path, text: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = sibling(path, "tmp");
    let written = (|| {
        let mut file = std::fs::File::create(&temporary)?;
        file.write_all(text)?;
        // On the disk before the rename, so the new name never points at
        // text the system has not stored yet.
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temporary, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}
