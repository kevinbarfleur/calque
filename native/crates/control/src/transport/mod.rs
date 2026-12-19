//! The local endpoint: a named pipe on Windows, a Unix socket elsewhere.
//! Never a network listener.
//!
//! Both refuse other accounts at the operating system level, before the
//! token is even read:
//!
//! - Windows: the pipe's security descriptor has an explicit, protected DACL
//!   that grants access to the current user's SID alone and denies network
//!   logons; remote clients are rejected; the first instance is created with
//!   `FILE_FLAG_FIRST_PIPE_INSTANCE` under a random name, so no other
//!   process can have created it first. A client checks that the pipe's
//!   owner is its own user and, when it knows it, that the serving process
//!   is the one the discovery file names, before it sends the token.
//! - macOS and Linux: the socket lives in a new directory of mode 0700 and
//!   has mode 0600; both sides check the peer's user id.

use std::io;
use std::path::Path;
use tokio::io::{AsyncRead, AsyncWrite};

#[cfg(unix)]
mod unix;
#[cfg(windows)]
pub(crate) mod windows;

#[cfg(unix)]
use unix as platform;
#[cfg(windows)]
use windows as platform;

/// A connected byte stream to or from a peer.
pub trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

pub(crate) type BoxStream = Box<dyn Stream>;

/// Why a client could not reach an endpoint.
#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    #[error("nothing listens on {endpoint}: the instance has stopped")]
    NotRunning { endpoint: String },
    #[error("the endpoint {endpoint} is not served by the expected process: {reason}")]
    Identity { endpoint: String, reason: String },
    #[error("the endpoint {endpoint} could not be reached: {source}")]
    Io {
        endpoint: String,
        #[source]
        source: io::Error,
    },
}

/// Accepts connections on a new endpoint.
pub(crate) struct Listener {
    inner: platform::Listener,
}

impl Listener {
    /// Listens on a new endpoint with a random name. Must run inside a Tokio runtime.
    pub(crate) fn bind() -> io::Result<Self> {
        Ok(Self {
            inner: platform::Listener::bind()?,
        })
    }

    /// What clients connect to: the pipe name or the socket path.
    pub(crate) fn endpoint(&self) -> &str {
        self.inner.endpoint()
    }

    /// The next connection of the current user.
    pub(crate) async fn accept(&mut self) -> io::Result<BoxStream> {
        self.inner.accept().await
    }
}

/// Connects to an endpoint, after checking that it belongs to the current
/// user and, when `pid` is given, that this process serves it. Retries while
/// every pipe instance is busy, until `patience` runs out.
pub async fn connect(
    endpoint: &str,
    pid: Option<u32>,
    patience: std::time::Duration,
) -> Result<Box<dyn Stream>, ConnectError> {
    platform::connect(endpoint, pid, patience).await
}

/// Whether something accepts connections on this endpoint now.
pub(crate) fn is_live(endpoint: &str) -> bool {
    platform::is_live(endpoint)
}

/// Creates a new file only the current user can read or write.
pub(crate) fn write_private_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    platform::write_private_file(path, contents)
}
