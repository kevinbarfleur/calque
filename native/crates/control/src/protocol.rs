//! The messages on a control connection: newline-delimited JSON.
//!
//! A client sends requests and reads responses and events:
//!
//! ```text
//! -> {"id": 1, "method": "auth", "params": {"token": "…", "protocol": 1}}
//! <- {"id": 1, "result": {"protocol": 1, "app_version": "0.1.0", "pid": 4242}}
//! -> {"id": 2, "method": "ui.click", "params": {"target": {"id": "sidebar.search"}}}
//! <- {"id": 2, "result": {"x": 120.0, "y": 48.0, "id": "sidebar.search"}}
//! -> {"id": 3, "method": "ui.get", "params": {"id": "missing"}}
//! <- {"id": 3, "error": {"code": "not_found", "message": "no element `missing`"}}
//! -> {"id": 4, "method": "events.subscribe", "params": {"topics": ["notice"]}}
//! <- {"id": 4, "result": {"subscription": 1}}
//! <- {"subscription": 1, "event": {"topic": "notice", "level": "info", "text": "Saved"}}
//! <- {"subscription": 1, "end": {"reason": "the app closed the stream"}}
//! ```
//!
//! The request shape keeps the `method` and `params` names of the Electron
//! automation socket (`electron/automation/socket.ts`) and adds an `id`, so
//! one connection can carry several requests and a subscription's events.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// The protocol revision. A client announces the one it speaks in `auth`.
pub const PROTOCOL_VERSION: u32 = 1;

/// The method every connection must send first.
pub const AUTH_METHOD: &str = "auth";

/// Largest request line the server reads. A larger one is refused and the
/// connection closed, since the rest of the line cannot be trusted.
pub const MAX_REQUEST_BYTES: usize = 2 * 1024 * 1024;

/// Largest response line a client reads: room for a full-window screenshot.
pub const MAX_RESPONSE_BYTES: usize = 64 * 1024 * 1024;

/// The identifier a client gives a request; the response carries it back.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RequestId {
    Number(u64),
    Text(String),
}

impl fmt::Display for RequestId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => write!(formatter, "{number}"),
            Self::Text(text) => write!(formatter, "{text:?}"),
        }
    }
}

impl From<u64> for RequestId {
    fn from(number: u64) -> Self {
        Self::Number(number)
    }
}

/// One request from a client.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub id: RequestId,
    pub method: String,
    /// The method's parameters; absent and `null` mean none.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub params: Value,
}

impl Request {
    pub fn new(id: impl Into<RequestId>, method: impl Into<String>, params: Value) -> Self {
        Self {
            id: id.into(),
            method: method.into(),
            params,
        }
    }

    /// Reads one line. A line that is not a request gives the error to
    /// answer with, and the id when one could be read.
    pub fn parse(line: &str) -> Result<Self, (Option<RequestId>, Error)> {
        let value: Value = serde_json::from_str(line).map_err(|error| {
            (
                None,
                Error::new(
                    ErrorCode::InvalidRequest,
                    format!("the request is not JSON: {error}"),
                ),
            )
        })?;
        let id = value
            .get("id")
            .cloned()
            .and_then(|id| serde_json::from_value::<RequestId>(id).ok());
        serde_json::from_value(value).map_err(|error| {
            (
                id,
                Error::new(
                    ErrorCode::InvalidRequest,
                    format!(
                        "a request is {{\"id\": number or string, \"method\": string, \"params\": object}}: {error}"
                    ),
                ),
            )
        })
    }
}

/// Why a request failed, as stable codes scripts can test.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The connection did not authenticate first, or with a wrong token.
    Unauthorized,
    /// The line is not a request.
    InvalidRequest,
    /// The line is longer than [`MAX_REQUEST_BYTES`].
    RequestTooLarge,
    /// No method has this name.
    UnknownMethod,
    /// The parameters are missing, unknown or malformed.
    InvalidParams,
    /// No window, element, command, subscription or state path has this name.
    NotFound,
    /// The element exists but cannot be reached: clipped or outside the window.
    NotVisible,
    /// The command or element cannot act in the current state.
    Disabled,
    /// A wait ended before its condition held.
    Timeout,
    /// The app cannot answer now: still starting, or closing.
    Unavailable,
    /// This build or platform does not offer what was asked.
    Unsupported,
    /// Too many connections are open.
    Busy,
    /// A failure inside the app.
    Internal,
    /// A code this client does not know, from a newer app.
    #[serde(other)]
    Other,
}

impl ErrorCode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Unauthorized => "unauthorized",
            Self::InvalidRequest => "invalid_request",
            Self::RequestTooLarge => "request_too_large",
            Self::UnknownMethod => "unknown_method",
            Self::InvalidParams => "invalid_params",
            Self::NotFound => "not_found",
            Self::NotVisible => "not_visible",
            Self::Disabled => "disabled",
            Self::Timeout => "timeout",
            Self::Unavailable => "unavailable",
            Self::Unsupported => "unsupported",
            Self::Busy => "busy",
            Self::Internal => "internal",
            Self::Other => "other",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

/// The error of a failed request.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[error("{code}: {message}")]
pub struct Error {
    pub code: ErrorCode,
    pub message: String,
    /// Details for scripts, such as what a timed-out wait last observed.
    /// Boxed: errors travel in `Result`s, and an inline `Value` would make
    /// every one of them large (more so with `serde_json/preserve_order`,
    /// which another crate of the build may turn on).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<Box<Value>>,
}

impl Error {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            data: None,
        }
    }

    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(Box::new(data));
        self
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }

    pub fn invalid_params(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidParams, message)
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Unsupported, message)
    }

    pub fn internal(message: impl fmt::Display) -> Self {
        Self::new(ErrorCode::Internal, message.to_string())
    }
}

/// One response to a request: exactly one of `result` and `error`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Response {
    /// `null` when the request's id could not be read.
    pub id: Option<RequestId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<Error>,
}

impl Response {
    pub fn success(id: RequestId, result: Value) -> Self {
        Self {
            id: Some(id),
            result: Some(result),
            error: None,
        }
    }

    pub fn failure(id: Option<RequestId>, error: Error) -> Self {
        Self {
            id,
            result: None,
            error: Some(error),
        }
    }

    pub fn into_result(self) -> Result<Value, Error> {
        match (self.result, self.error) {
            (_, Some(error)) => Err(error),
            (Some(result), None) => Ok(result),
            (None, None) => Ok(Value::Null),
        }
    }
}

/// Why a subscription ended.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct End {
    pub reason: String,
}

/// A message of a subscription: one event, or its end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notification {
    pub subscription: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<End>,
}

/// Anything the server sends.
#[derive(Clone, Debug, PartialEq)]
pub enum Incoming {
    Response(Response),
    Notification(Notification),
}

impl Incoming {
    pub fn parse(line: &str) -> Result<Self, String> {
        let value: Value =
            serde_json::from_str(line).map_err(|error| format!("not JSON: {error}"))?;
        let parsed = if value.get("subscription").is_some() {
            serde_json::from_value(value).map(Self::Notification)
        } else {
            serde_json::from_value(value).map(Self::Response)
        };
        parsed.map_err(|error| format!("not a control message: {error}"))
    }
}

/// Encodes a message as one line, newline included.
pub fn encode_line(message: &impl Serialize) -> String {
    let mut line = serde_json::to_string(message).expect("control messages serialize");
    line.push('\n');
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn requests_take_number_or_text_ids_and_optional_params() {
        let request = Request::parse(r#"{"id": 7, "method": "app.info"}"#).unwrap();
        assert_eq!(request, Request::new(7, "app.info", Value::Null));
        let request =
            Request::parse(r#"{"id": "a", "method": "ui.get", "params": {"id": "x"}}"#).unwrap();
        assert_eq!(request.id, RequestId::Text("a".into()));
        assert_eq!(request.params, json!({"id": "x"}));
        let line = encode_line(&request);
        assert!(line.ends_with('\n') && !line[..line.len() - 1].contains('\n'));
        assert_eq!(Request::parse(&line).unwrap(), request);
    }

    #[test]
    fn a_malformed_request_says_why_and_keeps_its_id_when_it_can() {
        let (id, error) = Request::parse("{not json").unwrap_err();
        assert_eq!((id, error.code), (None, ErrorCode::InvalidRequest));
        let (id, error) = Request::parse(r#"{"id": 3}"#).unwrap_err();
        assert_eq!(id, Some(RequestId::Number(3)));
        assert_eq!(error.code, ErrorCode::InvalidRequest);
        let (id, error) =
            Request::parse(r#"{"id": 4, "method": "app.info", "extra": true}"#).unwrap_err();
        assert_eq!(id, Some(RequestId::Number(4)));
        assert!(error.message.contains("extra"), "{}", error.message);
        let (id, _) = Request::parse(r#"{"id": -1, "method": "x"}"#).unwrap_err();
        assert_eq!(id, None);
    }

    #[test]
    fn responses_and_notifications_round_trip() {
        let success = Response::success(1.into(), json!({"ok": true}));
        assert_eq!(
            serde_json::to_value(&success).unwrap(),
            json!({"id": 1, "result": {"ok": true}})
        );
        let failure = Response::failure(
            None,
            Error::not_found("no element `x`").with_data(json!({"id": "x"})),
        );
        assert_eq!(
            serde_json::to_value(&failure).unwrap(),
            json!({"id": null, "error": {"code": "not_found", "message": "no element `x`", "data": {"id": "x"}}})
        );
        for message in [
            Incoming::Response(success.clone()),
            Incoming::Response(failure.clone()),
        ] {
            let Incoming::Response(response) = &message else {
                unreachable!()
            };
            assert_eq!(Incoming::parse(&encode_line(response)).unwrap(), message);
        }
        let event = Notification {
            subscription: 2,
            event: Some(json!({"topic": "notice"})),
            end: None,
        };
        let end = Notification {
            subscription: 2,
            event: None,
            end: Some(End {
                reason: "closed".into(),
            }),
        };
        for notification in [event, end] {
            assert_eq!(
                Incoming::parse(&encode_line(&notification)).unwrap(),
                Incoming::Notification(notification)
            );
        }
        assert_eq!(failure.into_result().unwrap_err().code, ErrorCode::NotFound);
        assert_eq!(success.into_result().unwrap(), json!({"ok": true}));
    }

    #[test]
    fn error_codes_are_stable_snake_case_names() {
        for code in [
            ErrorCode::Unauthorized,
            ErrorCode::InvalidRequest,
            ErrorCode::RequestTooLarge,
            ErrorCode::UnknownMethod,
            ErrorCode::InvalidParams,
            ErrorCode::NotFound,
            ErrorCode::NotVisible,
            ErrorCode::Disabled,
            ErrorCode::Timeout,
            ErrorCode::Unavailable,
            ErrorCode::Unsupported,
            ErrorCode::Busy,
            ErrorCode::Internal,
        ] {
            assert_eq!(serde_json::to_value(code).unwrap(), code.name());
            assert_eq!(
                serde_json::from_value::<ErrorCode>(json!(code.name())).unwrap(),
                code
            );
        }
        // A newer app's code still reads.
        assert_eq!(
            serde_json::from_value::<ErrorCode>(json!("quota_exceeded")).unwrap(),
            ErrorCode::Other
        );
    }
}
