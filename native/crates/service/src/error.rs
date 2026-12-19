//! The failures of the client and of discovery.

use thiserror::Error;

/// Why a request or the discovery of the service failed.
///
/// Messages hold what a person needs to act: the operation, the address
/// or path, and the service's own error text when it sent one.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ServiceError {
    /// No service could be found or started.
    #[error("{0}")]
    Discovery(String),

    /// The request did not reach the service, or the connection broke.
    #[error("{operation}: the service did not answer ({detail})")]
    Transport { operation: String, detail: String },

    /// The service does not know what was asked for.
    #[error("{operation}: not found ({detail})")]
    NotFound { operation: String, detail: String },

    /// The service answered with another failure status.
    #[error("{operation}: the service answered {status} ({detail})")]
    Status {
        operation: String,
        status: u16,
        detail: String,
    },

    /// The service answered something this client cannot read.
    #[error("{operation}: unreadable answer ({detail})")]
    Decode { operation: String, detail: String },

    /// The address given is not a valid URL.
    #[error("invalid service address `{0}`")]
    Address(String),

    /// The service refused a write, with its reason's code
    /// (`REVERT_CONFLIT`, `CHANGEMENT_INCONNU`), its words and how to
    /// repair it; or this client may not write ([`READ_ONLY`]).
    #[error("{operation}: refused ({detail})")]
    Refused {
        operation: String,
        code: String,
        detail: String,
        repair: Option<String>,
    },
}

/// The code of a write refused before it was sent: the client has no writer.
pub const READ_ONLY: &str = "READ_ONLY";

impl ServiceError {
    /// Whether the service itself is out of reach, rather than refusing or
    /// missing one thing: a sign to check the connection.
    pub fn is_unreachable(&self) -> bool {
        matches!(self, Self::Transport { .. } | Self::Discovery(_))
    }
}
