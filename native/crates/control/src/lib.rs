//! The local control surface of the desktop app.
//!
//! Every action a person can take in the app, and every state they can see,
//! is reachable through a local endpoint: a named pipe restricted to the
//! current user on Windows, a Unix socket of mode 0600 elsewhere, never a
//! network port. A per-launch token in the profile directory's
//! `control.json` authenticates each connection. The messages are
//! newline-delimited JSON (see [`protocol`]), and every method has typed
//! parameters and results (see [`api`] and [`methods`]).
//!
//! This crate holds everything except the app's side:
//!
//! - [`Server`] accepts connections and answers them through a [`Handler`],
//!   which the desktop app implements on its windows;
//! - [`Client`] connects through a profile directory's discovery file;
//! - the `appctl` binary maps one subcommand to each method.
//!
//! The crate does not depend on GPUI. The automation tree it carries is
//! defined again in [`wire`]: `ui::automation::Tree` (and its `Node`,
//! `States`, `Role`, `Rect`, `TreeNode` and `Conflict`) must serialise to
//! exactly the shape [`wire::Tree`] reads, field names included.
//!
//! The protocol, the methods, the exit codes of `appctl` and the security
//! model are described in the crate's README.

pub mod api;
mod client;
pub mod discovery;
mod handler;
pub mod keys;
mod lines;
pub mod methods;
pub mod protocol;
pub mod query;
mod server;
pub mod transport;
pub mod wire;

pub use client::{Client, ClientError, Connection, SubscriptionMessage};
pub use discovery::{DISCOVERY_FILE, Discovery, DiscoveryError, resolve_profile};
pub use handler::{EventStream, Handler, Outcome};
pub use protocol::{Error, ErrorCode, PROTOCOL_VERSION};
pub use server::{MAX_WAIT_MS, Server, ServerOptions, StartError};
