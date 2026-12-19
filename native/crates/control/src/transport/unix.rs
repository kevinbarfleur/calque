//! The macOS and Linux endpoint: a Unix socket of mode 0600 in a new
//! directory of mode 0700.
//!
//! The socket does not live in the profile directory: a socket path is
//! limited to about 100 bytes, which a profile under a temporary directory
//! easily exceeds. The private directory also closes the moment between
//! `bind` and `chmod` when the socket has the default mode.

use super::{BoxStream, ConnectError};
use crate::discovery::random_hex;
use std::fs::{DirBuilder, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::net::{UnixListener, UnixStream};

const SOCKET_NAME: &str = "control.sock";

fn current_uid() -> u32 {
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    unsafe { libc::geteuid() }
}

pub(crate) struct Listener {
    directory: PathBuf,
    endpoint: String,
    listener: UnixListener,
}

impl Listener {
    pub(crate) fn bind() -> io::Result<Self> {
        let directory = std::env::temp_dir().join(format!("lwctl-{}", random_hex(8)?));
        // Fails if the name exists, so the directory is ours alone.
        DirBuilder::new().mode(0o700).create(&directory)?;
        let path = directory.join(SOCKET_NAME);
        let listener = match UnixListener::bind(&path) {
            Ok(listener) => listener,
            Err(error) => {
                let _ = std::fs::remove_dir(&directory);
                return Err(error);
            }
        };
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        let endpoint = path
            .to_str()
            .ok_or_else(|| io::Error::other("the temporary directory is not valid UTF-8"))?
            .to_string();
        Ok(Self {
            directory,
            endpoint,
            listener,
        })
    }

    pub(crate) fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub(crate) async fn accept(&mut self) -> io::Result<BoxStream> {
        loop {
            let (stream, _) = self.listener.accept().await?;
            // The modes already keep other users out; this is a second lock.
            match stream.peer_cred() {
                Ok(credentials) if credentials.uid() == current_uid() => {
                    return Ok(Box::new(stream));
                }
                _ => continue,
            }
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.endpoint);
        let _ = std::fs::remove_dir(&self.directory);
    }
}

pub(crate) async fn connect(
    endpoint: &str,
    pid: Option<u32>,
    _patience: Duration,
) -> Result<BoxStream, ConnectError> {
    let stream = UnixStream::connect(endpoint)
        .await
        .map_err(|source| match source.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => {
                ConnectError::NotRunning {
                    endpoint: endpoint.into(),
                }
            }
            _ => ConnectError::Io {
                endpoint: endpoint.into(),
                source,
            },
        })?;
    let identity = |reason: String| ConnectError::Identity {
        endpoint: endpoint.into(),
        reason,
    };
    let credentials = stream
        .peer_cred()
        .map_err(|error| identity(format!("its owner could not be read: {error}")))?;
    if credentials.uid() != current_uid() {
        return Err(identity("it belongs to another account".into()));
    }
    if let (Some(expected), Some(server)) = (pid, credentials.pid())
        && server as u32 != expected
    {
        return Err(identity(format!(
            "process {server} serves it, not process {expected}"
        )));
    }
    Ok(Box::new(stream))
}

pub(crate) fn is_live(endpoint: &str) -> bool {
    std::os::unix::net::UnixStream::connect(endpoint).is_ok()
}

pub(crate) fn write_private_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(contents)?;
    file.sync_all()
}
