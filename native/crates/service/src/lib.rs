//! The Levelsmith core's local HTTP service, as the application reads it.
//!
//! The core lives in the game repository (`experiences/levelsmith/`). Its
//! service, `atelier/serveur.py`, listens on 127.0.0.1 and answers the web
//! Atelier, the agents and this application with the same operations. This
//! crate holds:
//!
//! - [`model`]: the contract types, neutral and in English, decoded from the
//!   service's JSON. The data itself (titles, labels, names of lights and
//!   views) is French and is kept as the service sends it.
//! - [`Client`]: an asynchronous client of the service's routes, with typed
//!   errors ([`ServiceError`]).
//! - [`discovery`]: where the service is: `LEVELSMITH_SERVICE_URL`, or a
//!   service the application starts itself and owns ([`OwnedService`]).
//!
//! # Times
//!
//! The service writes times as the local clock time of the machine it runs
//! on, without an offset (`2026-12-17T03:16:17`), and names runs after their
//! start (`20261217-031606-946`). [`time`] reads both as instants in a time
//! zone the caller gives, the system's in the application.
//!
//! # Writing
//!
//! A client writes only once given a [`Writer`] ([`Client::writing_as`]):
//! the actor the service records. The person, `joueur`, is believed only
//! with the token the service was started with, which the application gives
//! the service it owns ([`Found::token`]). Writes so far: [`Client::revert`].
//! A refusal the service explains is [`ServiceError::Refused`].

pub mod client;
pub mod discovery;
mod error;
pub mod model;
mod owned;
pub mod time;

pub use client::{Client, Config, JOUEUR_HEADER, PERSON, Writer};
pub use discovery::{Found, Origin, Plan, discover};
pub use error::{READ_ONLY, ServiceError};
pub use owned::{Launch, OwnedService, SERVER_SCRIPT, free_port};
