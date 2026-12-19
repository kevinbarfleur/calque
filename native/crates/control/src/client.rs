//! The client: connects to an instance, authenticates, and calls methods.
//!
//! ```no_run
//! # async fn example() -> Result<(), control::ClientError> {
//! use control::{Client, methods, api::{ClickParams, Target}};
//! let mut client = Client::connect_profile("C:/temp/profile".as_ref()).await?;
//! let info = client.call::<methods::AppInfo>(Default::default()).await?;
//! client
//!     .call::<methods::UiClick>(ClickParams {
//!         window: None,
//!         target: Target::Id("sidebar.search".into()),
//!         button: Default::default(),
//!         modifiers: Default::default(),
//!         count: 1,
//!     })
//!     .await?;
//! # let _ = info; Ok(()) }
//! ```
//!
//! A client sends one request at a time and waits for its response; events
//! of its subscriptions that arrive meanwhile are kept for
//! [`Client::next_event`]. Use several clients for concurrent requests.

use crate::api::{AuthParams, AuthResult, Event, SubscribeParams, UnsubscribeParams};
use crate::discovery::{Discovery, DiscoveryError};
use crate::lines::{ReadError, read_line};
use crate::methods::{self, Method};
use crate::protocol::{
    Error, ErrorCode, Incoming, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, Notification,
    PROTOCOL_VERSION, Request, RequestId, encode_line,
};
use crate::transport::{self, ConnectError, Stream};
use serde_json::Value;
use std::collections::VecDeque;
use std::io;
use std::path::Path;
use std::time::Duration;
use tokio::io::{AsyncWriteExt, BufReader, ReadHalf, WriteHalf};

/// How long a client retries while every pipe instance is busy.
const PATIENCE: Duration = Duration::from_secs(5);

/// Why a call failed.
#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error(transparent)]
    Discovery(#[from] DiscoveryError),
    #[error(transparent)]
    Connect(#[from] ConnectError),
    #[error("the connection failed: {0}")]
    Io(#[from] io::Error),
    #[error("the app closed the connection")]
    Closed,
    #[error("the app sent something unexpected: {0}")]
    Protocol(String),
    /// The app answered with an error.
    #[error("{0}")]
    Remote(Error),
}

impl ClientError {
    /// The app's error code, when the app answered with an error.
    pub fn code(&self) -> Option<ErrorCode> {
        match self {
            Self::Remote(error) => Some(error.code),
            _ => None,
        }
    }
}

/// A raw connection: lines in, lines out. [`Client`] is built on it; tests
/// and tools use it to send what a well-behaved client would not.
pub struct Connection {
    reader: BufReader<ReadHalf<Box<dyn Stream>>>,
    writer: WriteHalf<Box<dyn Stream>>,
}

impl Connection {
    /// Opens a transport connection, checking the endpoint's owner and,
    /// when given, its process. Nothing is sent yet.
    pub async fn open(endpoint: &str, pid: Option<u32>) -> Result<Self, ClientError> {
        let stream = transport::connect(endpoint, pid, PATIENCE).await?;
        let (read, write) = tokio::io::split(stream);
        Ok(Self {
            reader: BufReader::new(read),
            writer: write,
        })
    }

    /// Sends one line as is; a newline is added when it has none.
    pub async fn send_line(&mut self, line: &str) -> Result<(), ClientError> {
        self.writer.write_all(line.as_bytes()).await?;
        if !line.ends_with('\n') {
            self.writer.write_all(b"\n").await?;
        }
        self.writer.flush().await?;
        Ok(())
    }

    pub async fn send(&mut self, request: &Request) -> Result<(), ClientError> {
        self.send_line(&encode_line(request)).await
    }

    /// The next message, or `None` once the app has closed the connection.
    pub async fn receive(&mut self) -> Result<Option<Incoming>, ClientError> {
        loop {
            let line = match read_line(&mut self.reader, MAX_RESPONSE_BYTES).await {
                Ok(Some(line)) => line,
                Ok(None) => return Ok(None),
                Err(ReadError::TooLarge) => {
                    return Err(ClientError::Protocol(format!(
                        "a message is larger than {MAX_RESPONSE_BYTES} bytes"
                    )));
                }
                // A pipe whose server closed reads as broken rather than ended.
                Err(ReadError::Io(error)) if error.kind() == io::ErrorKind::BrokenPipe => {
                    return Ok(None);
                }
                Err(ReadError::Io(error)) => return Err(error.into()),
            };
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            let text = std::str::from_utf8(&line)
                .map_err(|_| ClientError::Protocol("a message is not UTF-8".into()))?;
            return Incoming::parse(text)
                .map(Some)
                .map_err(ClientError::Protocol);
        }
    }
}

/// A message of a subscription.
#[derive(Clone, Debug, PartialEq)]
pub enum SubscriptionMessage {
    Event { subscription: u64, event: Event },
    End { subscription: u64, reason: String },
}

impl TryFrom<Notification> for SubscriptionMessage {
    type Error = ClientError;

    fn try_from(notification: Notification) -> Result<Self, ClientError> {
        let subscription = notification.subscription;
        match (notification.event, notification.end) {
            (Some(event), None) => serde_json::from_value(event)
                .map(|event| Self::Event {
                    subscription,
                    event,
                })
                .map_err(|error| {
                    ClientError::Protocol(format!("an event did not decode: {error}"))
                }),
            (None, Some(end)) => Ok(Self::End {
                subscription,
                reason: end.reason,
            }),
            _ => Err(ClientError::Protocol(
                "a subscription message carries exactly one of `event` and `end`".into(),
            )),
        }
    }
}

/// An authenticated connection to an instance.
pub struct Client {
    connection: Connection,
    next_id: u64,
    events: VecDeque<Notification>,
    server: AuthResult,
}

impl Client {
    /// Connects to the instance whose profile directory this is.
    pub async fn connect_profile(directory: &Path) -> Result<Self, ClientError> {
        Self::connect(&Discovery::read(directory)?).await
    }

    /// Connects to the instance a discovery file describes, checking that
    /// its process serves the endpoint.
    pub async fn connect(discovery: &Discovery) -> Result<Self, ClientError> {
        Self::open(&discovery.endpoint, &discovery.token, Some(discovery.pid)).await
    }

    /// Connects to an endpoint with a token, without a discovery file.
    pub async fn connect_endpoint(endpoint: &str, token: &str) -> Result<Self, ClientError> {
        Self::open(endpoint, token, None).await
    }

    async fn open(endpoint: &str, token: &str, pid: Option<u32>) -> Result<Self, ClientError> {
        let mut client = Self {
            connection: Connection::open(endpoint, pid).await?,
            next_id: 1,
            events: VecDeque::new(),
            server: AuthResult {
                protocol: PROTOCOL_VERSION,
                app_version: String::new(),
                pid: 0,
            },
        };
        client.server = client
            .call::<methods::Auth>(AuthParams {
                token: token.to_string(),
                protocol: PROTOCOL_VERSION,
            })
            .await?;
        Ok(client)
    }

    /// What the server said when the connection authenticated.
    pub fn server(&self) -> &AuthResult {
        &self.server
    }

    /// Calls a method with typed parameters and result.
    pub async fn call<M: Method>(&mut self, params: M::Params) -> Result<M::Result, ClientError> {
        let params = serde_json::to_value(params).map_err(|error| {
            ClientError::Protocol(format!("the parameters did not encode: {error}"))
        })?;
        let result = self.call_raw(M::NAME, params).await?;
        serde_json::from_value(result).map_err(|error| {
            ClientError::Protocol(format!("the result of {} did not decode: {error}", M::NAME))
        })
    }

    /// Calls a method by name with JSON parameters.
    pub async fn call_raw(&mut self, method: &str, params: Value) -> Result<Value, ClientError> {
        let id = self.next_id;
        self.next_id += 1;
        let line = encode_line(&Request::new(id, method, params));
        if line.len() > MAX_REQUEST_BYTES {
            return Err(ClientError::Remote(Error::new(
                ErrorCode::RequestTooLarge,
                format!("a request is limited to {MAX_REQUEST_BYTES} bytes"),
            )));
        }
        self.connection.send_line(&line).await?;
        loop {
            match self.connection.receive().await? {
                None => return Err(ClientError::Closed),
                Some(Incoming::Notification(notification)) => self.events.push_back(notification),
                Some(Incoming::Response(response)) => {
                    return match &response.id {
                        Some(RequestId::Number(number)) if *number == id => {
                            response.into_result().map_err(ClientError::Remote)
                        }
                        // An error about the connection itself, such as a line too large.
                        None if response.error.is_some() => {
                            response.into_result().map_err(ClientError::Remote)
                        }
                        other => Err(ClientError::Protocol(format!(
                            "a response to request {other:?} arrived while waiting for {id}"
                        ))),
                    };
                }
            }
        }
    }

    /// Starts a subscription on this connection; read it with [`Client::next_event`].
    pub async fn subscribe(&mut self, params: SubscribeParams) -> Result<u64, ClientError> {
        Ok(self
            .call::<methods::EventsSubscribe>(params)
            .await?
            .subscription)
    }

    pub async fn unsubscribe(&mut self, subscription: u64) -> Result<(), ClientError> {
        self.call::<methods::EventsUnsubscribe>(UnsubscribeParams { subscription })
            .await
            .map(|_| ())
    }

    /// The next event or end of a subscription; `None` once the app has
    /// closed the connection.
    pub async fn next_event(&mut self) -> Result<Option<SubscriptionMessage>, ClientError> {
        if let Some(notification) = self.events.pop_front() {
            return notification.try_into().map(Some);
        }
        match self.connection.receive().await? {
            None => Ok(None),
            Some(Incoming::Notification(notification)) => notification.try_into().map(Some),
            Some(Incoming::Response(response)) => Err(ClientError::Protocol(format!(
                "a response to request {:?} arrived while no request was pending",
                response.id
            ))),
        }
    }
}
