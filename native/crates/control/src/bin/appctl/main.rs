//! `appctl`: drive and inspect a running instance of the desktop app.
//!
//! The instance is found through its profile directory's `control.json`
//! (`--profile`, `LEVELSMITH_PROFILE_DIR`, or the app's default profile), or
//! named with `--endpoint` and `--token`. Each subcommand calls one method;
//! see `appctl --help` and the crate README for the exit codes.

mod args;
mod launch;
mod output;
#[cfg(test)]
mod tests;

use args::{Action, Cli, Global, Present};
use clap::Parser;
use control::api::{Screenshot, SubscribeParams};
use control::{Client, ClientError, DiscoveryError, ErrorCode, SubscriptionMessage};
use serde_json::{Value, json};
use std::io::{Read as _, Write as _};
use std::process::ExitCode;
use std::time::Duration;

/// The process exit codes, documented in `--help` and the README.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    App = 1,
    Usage = 2,
    Connection = 3,
    Timeout = 4,
}

impl Exit {
    /// The code a JSON error carries when the app did not give one.
    fn name(self) -> &'static str {
        match self {
            Self::App => "failed",
            Self::Usage => "usage",
            Self::Connection => "connection",
            Self::Timeout => "timeout",
        }
    }
}

/// Why a command line did not succeed.
#[derive(Debug)]
pub struct Failure {
    pub exit: Exit,
    pub message: String,
    /// The app's own error, when it answered with one.
    pub remote: Option<control::Error>,
}

impl Failure {
    pub fn new(exit: Exit, message: impl Into<String>) -> Self {
        Self {
            exit,
            message: message.into(),
            remote: None,
        }
    }

    fn client(error: ClientError) -> Self {
        let exit = exit_for(&error);
        let message = match &error {
            ClientError::Discovery(DiscoveryError::Missing { directory, .. }) => format!(
                "no instance runs on the profile {}: it has no control.json. Start one with `appctl launch --profile \"{}\"`",
                directory.display(),
                directory.display()
            ),
            other => other.to_string(),
        };
        Self {
            exit,
            message,
            remote: match error {
                ClientError::Remote(remote) => Some(remote),
                _ => None,
            },
        }
    }
}

/// The exit code of a failed call.
pub fn exit_for(error: &ClientError) -> Exit {
    match error {
        ClientError::Remote(error) => match error.code {
            ErrorCode::Unauthorized => Exit::Connection,
            ErrorCode::InvalidRequest
            | ErrorCode::InvalidParams
            | ErrorCode::UnknownMethod
            | ErrorCode::RequestTooLarge => Exit::Usage,
            ErrorCode::Timeout => Exit::Timeout,
            _ => Exit::App,
        },
        ClientError::Discovery(_)
        | ClientError::Connect(_)
        | ClientError::Io(_)
        | ClientError::Closed => Exit::Connection,
        ClientError::Protocol(_) => Exit::App,
    }
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            let _ = error.print();
            return ExitCode::from(if error.use_stderr() {
                Exit::Usage as u8
            } else {
                0
            });
        }
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a Tokio runtime starts");
    match runtime.block_on(run(&cli)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            report(&failure, cli.global.json);
            ExitCode::from(failure.exit as u8)
        }
    }
}

fn report(failure: &Failure, json: bool) {
    if json {
        let error = match &failure.remote {
            Some(remote) => serde_json::to_value(remote).expect("errors serialize"),
            None => json!({ "code": failure.exit.name(), "message": failure.message }),
        };
        eprintln!("{}", json!({ "error": error, "exit": failure.exit as u8 }));
    } else {
        eprintln!("error: {}", failure.message);
    }
}

/// Standard input with one trailing line break removed, as a shell's
/// `$(...)` does, so `echo text | appctl type --stdin` does not press Enter.
fn read_stdin() -> std::io::Result<String> {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text)?;
    if text.ends_with('\n') {
        text.pop();
        if text.ends_with('\r') {
            text.pop();
        }
    }
    Ok(text)
}

async fn run(cli: &Cli) -> Result<(), Failure> {
    let action = cli
        .command
        .action(&cli.global, read_stdin)
        .map_err(|message| Failure::new(Exit::Usage, message))?;
    match action {
        Action::Launch(args) => launch::run(&cli.global, &args).await,
        Action::Call {
            method,
            params,
            present,
            deadline_ms,
        } => {
            let deadline = deadline_ms.unwrap_or(cli.global.request_timeout);
            let mut client = connect(&cli.global).await?;
            let result = tokio::time::timeout(
                Duration::from_millis(deadline),
                client.call_raw(&method, params),
            )
            .await
            .map_err(|_| {
                Failure::new(
                    Exit::Timeout,
                    format!("no answer to {method} within {deadline} ms"),
                )
            })?
            .map_err(Failure::client)?;
            present_result(&method, &result, &present, cli.global.json)
        }
        Action::Subscribe {
            params,
            count,
            duration_ms,
        } => events(&cli.global, params, count, duration_ms).await,
    }
}

async fn connect(global: &Global) -> Result<Client, Failure> {
    let connecting = async {
        let connected = match (&global.endpoint, &global.token) {
            (Some(endpoint), Some(token)) => Client::connect_endpoint(endpoint, token).await,
            (Some(_), None) => return Err(Failure::new(Exit::Usage, "--endpoint needs --token")),
            (None, _) => {
                let profile =
                    control::resolve_profile(global.profile.as_deref()).ok_or_else(|| {
                        Failure::new(Exit::Usage, "no profile directory is known: give --profile")
                    })?;
                Client::connect_profile(&profile).await
            }
        };
        connected.map_err(Failure::client)
    };
    tokio::time::timeout(Duration::from_millis(global.request_timeout), connecting)
        .await
        .map_err(|_| {
            Failure::new(
                Exit::Timeout,
                format!(
                    "the app did not accept the connection within {} ms",
                    global.request_timeout
                ),
            )
        })?
}

fn present_result(
    method: &str,
    result: &Value,
    present: &Present,
    json: bool,
) -> Result<(), Failure> {
    match present {
        Present::Raw => println!("{}", output::pretty(result)),
        Present::Result if json => println!("{}", output::pretty(result)),
        Present::Result => println!("{}", output::render(method, result)),
        Present::Screenshot { out } => {
            let shot: Screenshot = serde_json::from_value(result.clone()).map_err(|error| {
                Failure::new(Exit::App, format!("the screenshot did not decode: {error}"))
            })?;
            let out = std::path::absolute(out).unwrap_or_else(|_| out.clone());
            if let Some(parent) = out.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(&out, &shot.png).map_err(|error| {
                Failure::new(
                    Exit::App,
                    format!("{} could not be written: {error}", out.display()),
                )
            })?;
            if json {
                println!(
                    "{}",
                    output::pretty(&json!({
                        "path": out,
                        "width": shot.width,
                        "height": shot.height,
                        "scale_factor": shot.scale_factor,
                        "bytes": shot.png.len(),
                    }))
                );
            } else {
                println!(
                    "wrote {} ({}x{} px)",
                    out.display(),
                    shot.width,
                    shot.height
                );
            }
        }
    }
    Ok(())
}

async fn events(
    global: &Global,
    params: SubscribeParams,
    count: Option<usize>,
    duration_ms: Option<u64>,
) -> Result<(), Failure> {
    let mut client = connect(global).await?;
    tokio::time::timeout(
        Duration::from_millis(global.request_timeout),
        client.subscribe(params),
    )
    .await
    .map_err(|_| Failure::new(Exit::Timeout, "the subscription was not confirmed in time"))?
    .map_err(Failure::client)?;
    if count == Some(0) {
        return Ok(());
    }
    let until = duration_ms.map(|ms| tokio::time::Instant::now() + Duration::from_millis(ms));
    let mut received = 0;
    loop {
        let next = match until {
            Some(until) => match tokio::time::timeout_at(until, client.next_event()).await {
                Ok(next) => next,
                Err(_) => return Ok(()),
            },
            None => client.next_event().await,
        };
        match next.map_err(Failure::client)? {
            Some(SubscriptionMessage::Event { event, .. }) => {
                if global.json {
                    println!(
                        "{}",
                        serde_json::to_string(&event).expect("events serialize")
                    );
                } else {
                    println!("{}", output::event_line(&event));
                }
                let _ = std::io::stdout().flush();
                received += 1;
                if count.is_some_and(|count| received >= count) {
                    return Ok(());
                }
            }
            Some(SubscriptionMessage::End { reason, .. }) => {
                eprintln!("the subscription ended: {reason}");
                return Ok(());
            }
            None => {
                return Err(Failure::new(
                    Exit::Connection,
                    "the app closed the connection",
                ));
            }
        }
    }
}
