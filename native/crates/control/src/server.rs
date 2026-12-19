//! The control server: accepts local connections, authenticates them and
//! answers their requests through a [`Handler`].
//!
//! Each connection is served by three tasks: a reader that parses lines, a
//! processor that answers requests one at a time in the order they came, and
//! a writer that sends responses and events. Subscriptions forward their
//! events through the same writer, between responses. Open a second
//! connection to run requests side by side.
//!
//! A connection ends when the client closes it (queued requests are still
//! answered), when it sends a line longer than the limit, when its writes
//! fail, or when the server shuts down. Its subscriptions end with it.

use crate::api::{AuthParams, AuthResult, Empty, Found, SubscribeParams, WaitParams, WaitResult};
use crate::discovery::{Discovery, new_token, tokens_match};
use crate::handler::{EventStream, Handler, Outcome};
use crate::lines::{ReadError, read_line};
use crate::methods::{self as m, Method};
use crate::protocol::{
    AUTH_METHOD, End, Error, ErrorCode, MAX_REQUEST_BYTES, Notification, PROTOCOL_VERSION, Request,
    RequestId, Response, encode_line,
};
use crate::query;
use crate::transport::{BoxStream, Listener};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::future::Future;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{Semaphore, mpsc, watch};
use tokio::task::{AbortHandle, JoinHandle, JoinSet};

/// How long a new connection has to authenticate.
const AUTH_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a refused connection stays open so its client can read why.
const LINGER: Duration = Duration::from_secs(2);
/// The longest `ui.wait`.
pub const MAX_WAIT_MS: u64 = 10 * 60 * 1000;
/// Lines waiting to be written on one connection.
const OUTGOING_QUEUE: usize = 256;
/// Requests read ahead of the one being answered.
const REQUEST_QUEUE: usize = 64;

/// How to start a server.
#[derive(Clone, Debug)]
pub struct ServerOptions {
    /// Where the discovery file goes: the app's profile directory.
    pub directory: PathBuf,
    /// Reported in the discovery file and in `auth`.
    pub app_version: String,
    /// Connections open at once; more are refused with `busy`.
    pub max_connections: usize,
}

impl ServerOptions {
    pub fn new(directory: impl Into<PathBuf>, app_version: impl Into<String>) -> Self {
        Self {
            directory: directory.into(),
            app_version: app_version.into(),
            max_connections: 64,
        }
    }
}

/// Why a server did not start.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error("another instance (process {pid}) is controlled through {file}")]
    InUse { pid: u32, file: PathBuf },
    #[error("the control endpoint could not be created: {0}")]
    Listen(#[source] io::Error),
    #[error("the discovery file {file} could not be written: {source}")]
    Discovery {
        file: PathBuf,
        #[source]
        source: io::Error,
    },
}

struct Shared {
    handler: Arc<dyn Handler>,
    token: String,
    app_version: String,
    connections: Arc<Semaphore>,
}

/// A running control server. Dropping it stops accepting connections,
/// closes the open ones and removes the discovery file; [`Server::shutdown`]
/// does the same and waits until the connections are closed.
pub struct Server {
    discovery: Discovery,
    directory: PathBuf,
    shutdown: watch::Sender<bool>,
    task: Option<JoinHandle<()>>,
}

impl Server {
    /// Listens on a new endpoint and announces it in the discovery file of
    /// `options.directory`. Must run inside a Tokio runtime.
    pub async fn start(
        handler: Arc<dyn Handler>,
        options: ServerOptions,
    ) -> Result<Self, StartError> {
        if let Ok(existing) = Discovery::read(&options.directory)
            && crate::transport::is_live(&existing.endpoint)
        {
            return Err(StartError::InUse {
                pid: existing.pid,
                file: Discovery::path(&options.directory),
            });
        }
        let listener = Listener::bind().map_err(StartError::Listen)?;
        let token = new_token().map_err(StartError::Listen)?;
        let discovery = Discovery::new(
            listener.endpoint().to_string(),
            token.clone(),
            options.app_version.clone(),
        );
        discovery
            .write(&options.directory)
            .map_err(|source| StartError::Discovery {
                file: Discovery::path(&options.directory),
                source,
            })?;
        let shared = Arc::new(Shared {
            handler,
            token,
            app_version: options.app_version,
            connections: Arc::new(Semaphore::new(options.max_connections.max(1))),
        });
        let (shutdown, signal) = watch::channel(false);
        let task = tokio::spawn(accept_loop(listener, shared, signal));
        Ok(Self {
            discovery,
            directory: options.directory,
            shutdown,
            task: Some(task),
        })
    }

    /// What the discovery file says.
    pub fn discovery(&self) -> &Discovery {
        &self.discovery
    }

    pub fn endpoint(&self) -> &str {
        &self.discovery.endpoint
    }

    /// The discovery file.
    pub fn discovery_path(&self) -> PathBuf {
        Discovery::path(&self.directory)
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// Stops accepting, closes every connection and removes the discovery file.
    pub async fn shutdown(mut self) {
        let _ = self.shutdown.send(true);
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
        self.discovery.remove_if_current(&self.directory);
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.shutdown.send(true);
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.discovery.remove_if_current(&self.directory);
    }
}

async fn accept_loop(
    mut listener: Listener,
    shared: Arc<Shared>,
    mut signal: watch::Receiver<bool>,
) {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            _ = signal.changed() => break,
            accepted = listener.accept() => match accepted {
                Ok(stream) => {
                    connections.spawn(serve(stream, shared.clone(), signal.clone()));
                }
                Err(error) => {
                    log::warn!("control: a connection failed: {error}");
                    // Never spin on a persistent failure.
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            },
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
        }
    }
    drop(listener);
    let closing = async { while connections.join_next().await.is_some() {} };
    if tokio::time::timeout(LINGER, closing).await.is_err() {
        connections.abort_all();
    }
}

/// Writes queued lines until the queue closes or a write fails. A failure
/// drops the queue's receiver, which tells the connection its client is gone.
async fn write_loop<W: AsyncWrite + Unpin>(mut writer: W, mut lines: mpsc::Receiver<String>) {
    while let Some(line) = lines.recv().await {
        if writer.write_all(line.as_bytes()).await.is_err() || writer.flush().await.is_err() {
            return;
        }
    }
    let _ = writer.shutdown().await;
}

/// Keeps a refused connection open until its client hangs up, or briefly,
/// so the client reads the answer before the stream closes.
async fn linger<R: tokio::io::AsyncBufRead + Unpin>(reader: &mut R) {
    let drain = async { while let Ok(Some(_)) = read_line(reader, MAX_REQUEST_BYTES).await {} };
    let _ = tokio::time::timeout(LINGER, drain).await;
}

/// Sends a last answer, then closes the connection once the client has read it.
async fn refuse<R: tokio::io::AsyncBufRead + Unpin>(
    out: mpsc::Sender<String>,
    writer: JoinHandle<()>,
    reader: &mut R,
    response: Response,
) {
    let _ = out.send(encode_line(&response)).await;
    drop(out);
    let _ = writer.await;
    linger(reader).await;
}

async fn serve(stream: BoxStream, shared: Arc<Shared>, mut signal: watch::Receiver<bool>) {
    let (read, write) = tokio::io::split(stream);
    let mut reader = BufReader::new(read);
    let (out, outgoing) = mpsc::channel::<String>(OUTGOING_QUEUE);
    let writer = tokio::spawn(write_loop(write, outgoing));

    let Ok(_permit) = shared.connections.clone().try_acquire_owned() else {
        let error = Error::new(ErrorCode::Busy, "too many control connections are open");
        refuse(out, writer, &mut reader, Response::failure(None, error)).await;
        return;
    };

    let first = tokio::select! {
        _ = signal.changed() => return,
        first = tokio::time::timeout(AUTH_TIMEOUT, read_line(&mut reader, MAX_REQUEST_BYTES)) => first,
    };
    let line = match first {
        Ok(Ok(Some(line))) => line,
        Ok(Ok(None)) | Ok(Err(ReadError::Io(_))) => return,
        Ok(Err(ReadError::TooLarge)) => {
            let error = Error::new(ErrorCode::RequestTooLarge, "the request is too large");
            refuse(out, writer, &mut reader, Response::failure(None, error)).await;
            return;
        }
        Err(_) => {
            let error = Error::new(ErrorCode::Unauthorized, "no authentication arrived in time");
            refuse(out, writer, &mut reader, Response::failure(None, error)).await;
            return;
        }
    };
    match authenticate(&shared, &line) {
        Ok(response) => {
            if out.send(encode_line(&response)).await.is_err() {
                return;
            }
        }
        Err(refused) => {
            refuse(out, writer, &mut reader, refused.response()).await;
            return;
        }
    }

    let subscriptions = Subscriptions::default();
    let (requests, queue) = mpsc::channel::<Request>(REQUEST_QUEUE);
    let mut processor = tokio::spawn(process(
        shared.clone(),
        queue,
        out.clone(),
        subscriptions.clone(),
    ));
    let mut aborted = false;
    let mut fatal = None;
    loop {
        tokio::select! {
            _ = signal.changed() => {
                aborted = true;
                break;
            }
            _ = out.closed() => {
                aborted = true;
                break;
            }
            line = read_line(&mut reader, MAX_REQUEST_BYTES) => match line {
                Ok(Some(line)) => {
                    if line.iter().all(u8::is_ascii_whitespace) {
                        continue;
                    }
                    match parse(&line) {
                        Ok(request) => {
                            if requests.send(request).await.is_err() {
                                break;
                            }
                        }
                        Err(refused) => {
                            let _ = out.send(encode_line(&refused.response())).await;
                        }
                    }
                }
                Ok(None) => break,
                Err(ReadError::TooLarge) => {
                    fatal = Some(Error::new(
                        ErrorCode::RequestTooLarge,
                        format!("a request line is limited to {MAX_REQUEST_BYTES} bytes"),
                    ));
                    break;
                }
                Err(ReadError::Io(_)) => {
                    aborted = true;
                    break;
                }
            },
        }
    }
    drop(requests);
    if aborted || fatal.is_some() {
        processor.abort();
        let _ = processor.await;
    } else {
        // The client closed its side: answer what it already sent.
        tokio::select! {
            _ = &mut processor => {}
            _ = signal.changed() => {
                processor.abort();
                let _ = processor.await;
            }
        }
    }
    subscriptions.stop_all();
    match fatal {
        Some(error) => refuse(out, writer, &mut reader, Response::failure(None, error)).await,
        None => {
            drop(out);
            let _ = writer.await;
        }
    }
}

/// A line answered with an error: the request's id when it could be read.
/// Smaller than the [`Response`] it becomes, which also has room for a result.
struct Refused {
    id: Option<RequestId>,
    error: Error,
}

impl Refused {
    fn response(self) -> Response {
        Response::failure(self.id, self.error)
    }
}

fn parse(line: &[u8]) -> Result<Request, Refused> {
    let text = std::str::from_utf8(line).map_err(|_| Refused {
        id: None,
        error: Error::new(ErrorCode::InvalidRequest, "the request is not UTF-8"),
    })?;
    Request::parse(text).map_err(|(id, error)| Refused { id, error })
}

/// The answer to the first line: a success, or the refusal to send before closing.
fn authenticate(shared: &Shared, line: &[u8]) -> Result<Response, Refused> {
    let request = parse(line)?;
    let refuse = |code, message: String| Refused {
        id: Some(request.id.clone()),
        error: Error::new(code, message),
    };
    if request.method != AUTH_METHOD {
        return Err(refuse(
            ErrorCode::Unauthorized,
            format!(
                "authenticate first: send `{AUTH_METHOD}` with the token of the instance's control.json"
            ),
        ));
    }
    let params: AuthParams = decode::<m::Auth>(request.params.clone()).map_err(|_| {
        refuse(
            ErrorCode::Unauthorized,
            "`auth` takes {\"token\": string, \"protocol\": number}".into(),
        )
    })?;
    if params.protocol != PROTOCOL_VERSION {
        return Err(refuse(
            ErrorCode::Unsupported,
            format!(
                "this app speaks protocol {PROTOCOL_VERSION}, not {}",
                params.protocol
            ),
        ));
    }
    if !tokens_match(&params.token, &shared.token) {
        return Err(refuse(
            ErrorCode::Unauthorized,
            "wrong token: read it from the instance's control.json".into(),
        ));
    }
    let result = AuthResult {
        protocol: PROTOCOL_VERSION,
        app_version: shared.app_version.clone(),
        pid: std::process::id(),
    };
    Ok(Response::success(
        request.id,
        serde_json::to_value(result).expect("the auth result serializes"),
    ))
}

/// What answering a request produced.
enum Reply {
    Value(Value),
    /// A subscription to start once its response is sent, so the response
    /// arrives before the first event.
    Subscribed {
        id: u64,
        stream: EventStream,
        params: SubscribeParams,
    },
}

async fn process(
    shared: Arc<Shared>,
    mut queue: mpsc::Receiver<Request>,
    out: mpsc::Sender<String>,
    subscriptions: Subscriptions,
) {
    while let Some(request) = queue.recv().await {
        let id = request.id.clone();
        let (response, subscription) = match dispatch(&shared, &subscriptions, &out, request).await
        {
            Ok(Reply::Value(value)) => (Response::success(id, value), None),
            Ok(Reply::Subscribed {
                id: subscription,
                stream,
                params,
            }) => (
                Response::success(id, json!({ "subscription": subscription })),
                Some((subscription, stream, params)),
            ),
            Err(error) => (Response::failure(Some(id), error), None),
        };
        if out.send(encode_line(&response)).await.is_err() {
            return;
        }
        if let Some((subscription, stream, params)) = subscription {
            subscriptions.start(subscription, stream, params, out.clone());
        }
    }
}

fn decode<M: Method>(params: Value) -> Result<M::Params, Error> {
    let params = if params.is_null() {
        Value::Object(Map::new())
    } else {
        params
    };
    serde_json::from_value(params)
        .map_err(|error| Error::invalid_params(format!("{}: {error}", M::NAME)))
}

/// Decodes the parameters, runs the call and encodes its result.
async fn answer<M, F, Fut>(params: Value, call: F) -> Result<Value, Error>
where
    M: Method,
    F: FnOnce(M::Params) -> Fut,
    Fut: Future<Output = Outcome<M::Result>>,
{
    let params = decode::<M>(params)?;
    let result = call(params).await?;
    serde_json::to_value(result).map_err(Error::internal)
}

fn check(condition: bool, message: &str) -> Result<(), Error> {
    if condition {
        Ok(())
    } else {
        Err(Error::invalid_params(message))
    }
}

async fn dispatch(
    shared: &Shared,
    subscriptions: &Subscriptions,
    out: &mpsc::Sender<String>,
    request: Request,
) -> Result<Reply, Error> {
    let handler = shared.handler.as_ref();
    let params = request.params;
    let value = match request.method.as_str() {
        m::Auth::NAME => Err(Error::new(
            ErrorCode::InvalidRequest,
            "this connection is authenticated already",
        )),
        m::AppInfo::NAME => answer::<m::AppInfo, _, _>(params, |_| handler.app_info()).await,
        m::AppQuit::NAME => answer::<m::AppQuit, _, _>(params, |_| handler.app_quit()).await,
        m::AppQueue::NAME => answer::<m::AppQueue, _, _>(params, |_| handler.app_queue()).await,
        m::ProfilePaths::NAME => {
            answer::<m::ProfilePaths, _, _>(params, |_| handler.profile_paths()).await
        }
        m::WindowList::NAME => {
            answer::<m::WindowList, _, _>(params, |_| handler.window_list()).await
        }
        m::WindowFocus::NAME => {
            answer::<m::WindowFocus, _, _>(params, |p| handler.window_focus(p)).await
        }
        m::WindowResize::NAME => {
            answer::<m::WindowResize, _, _>(params, move |p| async move {
                check(
                    p.width.is_finite() && p.height.is_finite() && p.width > 0. && p.height > 0.,
                    "the width and the height must be positive",
                )?;
                handler.window_resize(p).await
            })
            .await
        }
        m::WindowMove::NAME => {
            answer::<m::WindowMove, _, _>(params, move |p| async move {
                check(
                    p.x.is_finite() && p.y.is_finite(),
                    "the position must be finite",
                )?;
                handler.window_move(p).await
            })
            .await
        }
        m::WindowMinimize::NAME => {
            answer::<m::WindowMinimize, _, _>(params, |p| handler.window_minimize(p)).await
        }
        m::WindowMaximize::NAME => {
            answer::<m::WindowMaximize, _, _>(params, |p| handler.window_maximize(p)).await
        }
        m::WindowClose::NAME => {
            answer::<m::WindowClose, _, _>(params, |p| handler.window_close(p)).await
        }
        m::WindowScheme::NAME => {
            answer::<m::WindowScheme, _, _>(params, |p| handler.window_scheme(p)).await
        }
        m::UiTree::NAME => {
            answer::<m::UiTree, _, _>(params, move |q| async move {
                q.tree(&handler.ui_snapshot(q.window).await?)
            })
            .await
        }
        m::UiFind::NAME => {
            answer::<m::UiFind, _, _>(params, move |q| async move {
                let tree = handler.ui_snapshot(q.window).await?;
                Ok::<_, Error>(Found {
                    nodes: q.find(&tree)?,
                })
            })
            .await
        }
        m::UiGet::NAME => {
            answer::<m::UiGet, _, _>(params, move |p| async move {
                query::get(&handler.ui_snapshot(p.window).await?, &p.id)
            })
            .await
        }
        m::UiClick::NAME => {
            answer::<m::UiClick, _, _>(params, move |p| async move {
                check(
                    (1..=3).contains(&p.count),
                    "the click count is 1, 2 (double) or 3 (triple)",
                )?;
                handler.ui_click(p).await
            })
            .await
        }
        m::UiHover::NAME => answer::<m::UiHover, _, _>(params, |p| handler.ui_hover(p)).await,
        m::UiPress::NAME => answer::<m::UiPress, _, _>(params, |p| handler.ui_press(p)).await,
        m::UiRelease::NAME => answer::<m::UiRelease, _, _>(params, |p| handler.ui_release(p)).await,
        m::UiDrag::NAME => {
            answer::<m::UiDrag, _, _>(params, move |p| async move {
                check(
                    (1..=1000).contains(&p.steps),
                    "a drag takes from 1 to 1000 steps",
                )?;
                handler.ui_drag(p).await
            })
            .await
        }
        m::UiScroll::NAME => {
            answer::<m::UiScroll, _, _>(params, move |p| async move {
                check(
                    p.dx.is_finite() && p.dy.is_finite(),
                    "the scroll amounts must be finite",
                )?;
                handler.ui_scroll(p).await
            })
            .await
        }
        m::UiDrop::NAME => {
            answer::<m::UiDrop, _, _>(params, move |p| async move {
                check(
                    p.phase == crate::api::DropPhase::Leave || !p.paths.is_empty(),
                    "give the paths of the files dragged",
                )?;
                check(
                    p.paths.iter().all(|path| !path.trim().is_empty()),
                    "a dragged path cannot be empty",
                )?;
                handler.ui_drop(p).await
            })
            .await
        }
        m::UiFocus::NAME => answer::<m::UiFocus, _, _>(params, |p| handler.ui_focus(p)).await,
        m::UiKey::NAME => {
            answer::<m::UiKey, _, _>(params, move |p| async move {
                check(!p.keys.is_empty(), "give at least one keystroke")?;
                for key in &p.keys {
                    crate::keys::validate(key).map_err(Error::invalid_params)?;
                }
                handler.ui_key(p).await
            })
            .await
        }
        m::UiType::NAME => {
            answer::<m::UiType, _, _>(params, move |p| async move {
                check(!p.text.is_empty(), "give the text to type")?;
                handler.ui_type(p).await
            })
            .await
        }
        m::UiWait::NAME => answer::<m::UiWait, _, _>(params, |p| wait(handler, p)).await,
        m::UiScreenshot::NAME => {
            answer::<m::UiScreenshot, _, _>(params, |p| handler.ui_screenshot(p)).await
        }
        m::CommandList::NAME => {
            answer::<m::CommandList, _, _>(params, |p| handler.command_list(p)).await
        }
        m::CommandRun::NAME => {
            answer::<m::CommandRun, _, _>(params, move |p| async move {
                check(!p.id.trim().is_empty(), "give the command's id")?;
                handler.command_run(p).await
            })
            .await
        }
        m::StateGet::NAME => {
            answer::<m::StateGet, _, _>(params, move |p| async move {
                query::select_state(handler.state().await?, p.path.as_deref())
            })
            .await
        }
        m::EventsSubscribe::NAME => {
            let params = decode::<m::EventsSubscribe>(params)?;
            let stream = handler.events_subscribe(params.clone()).await?;
            return Ok(Reply::Subscribed {
                id: subscriptions.reserve(),
                stream,
                params,
            });
        }
        m::EventsUnsubscribe::NAME => {
            answer::<m::EventsUnsubscribe, _, _>(params, move |p| async move {
                subscriptions.stop(p.subscription, out).await?;
                Ok::<_, Error>(Empty {})
            })
            .await
        }
        m::LogTail::NAME => {
            answer::<m::LogTail, _, _>(params, move |p| async move {
                check(p.lines <= 100_000, "at most 100000 lines")?;
                handler.log_tail(p).await
            })
            .await
        }
        m::PerfSample::NAME => {
            answer::<m::PerfSample, _, _>(params, |p| handler.perf_sample(p)).await
        }
        other => Err(Error::new(
            ErrorCode::UnknownMethod,
            format!("no method `{other}`; `appctl --help` lists them"),
        )),
    };
    value.map(Reply::Value)
}

/// `ui.wait`: polls the tree, or the app state, until the condition holds.
/// An `unavailable` answer (no window yet) counts as "not yet".
async fn wait(handler: &dyn Handler, params: WaitParams) -> Outcome<WaitResult> {
    if params.timeout_ms > MAX_WAIT_MS {
        return Err(Error::invalid_params(format!(
            "a wait lasts at most {MAX_WAIT_MS} ms"
        )));
    }
    let interval = Duration::from_millis(params.interval_ms.clamp(10, 5_000));
    let start = Instant::now();
    let deadline = start + Duration::from_millis(params.timeout_ms);
    let mut last = None;
    loop {
        let elapsed = start.elapsed().as_millis() as u64;
        let checked = if params.until.reads_state() {
            handler
                .state()
                .await
                .map(|state| params.until.check(None, Some(&state), elapsed))
        } else {
            handler
                .ui_snapshot(params.window)
                .await
                .map(|tree| params.until.check(Some(&tree), None, elapsed))
        };
        match checked {
            Ok(checked) if checked.holds => return Ok(checked.observed),
            Ok(checked) => last = Some(checked.observed),
            Err(error) if error.code == ErrorCode::Unavailable => {}
            Err(error) => return Err(error),
        }
        let now = Instant::now();
        if now >= deadline {
            return Err(Error::new(
                ErrorCode::Timeout,
                format!("the condition did not hold within {} ms", params.timeout_ms),
            )
            .with_data(json!({ "until": params.until, "observed": last })));
        }
        tokio::time::sleep(interval.min(deadline - now)).await;
    }
}

/// The subscriptions of one connection.
#[derive(Clone, Default)]
struct Subscriptions {
    inner: Arc<Mutex<SubscriptionTable>>,
}

#[derive(Default)]
struct SubscriptionTable {
    next: u64,
    running: HashMap<u64, AbortHandle>,
}

fn end_line(subscription: u64, reason: &str) -> String {
    encode_line(&Notification {
        subscription,
        event: None,
        end: Some(End {
            reason: reason.into(),
        }),
    })
}

impl Subscriptions {
    fn reserve(&self) -> u64 {
        let mut table = self
            .inner
            .lock()
            .expect("the subscription table is never poisoned");
        table.next += 1;
        table.next
    }

    fn start(
        &self,
        id: u64,
        mut stream: EventStream,
        params: SubscribeParams,
        out: mpsc::Sender<String>,
    ) {
        let this = self.clone();
        // The table stays locked until the task is registered, so a stream
        // that ends at once cannot unregister before it is registered.
        let mut table = self
            .inner
            .lock()
            .expect("the subscription table is never poisoned");
        let task = tokio::spawn(async move {
            while let Some(event) = stream.recv().await {
                if !params.wants(event.topic()) {
                    continue;
                }
                let line = encode_line(&Notification {
                    subscription: id,
                    event: Some(serde_json::to_value(&event).expect("events serialize")),
                    end: None,
                });
                if out.send(line).await.is_err() {
                    return;
                }
            }
            this.inner
                .lock()
                .expect("the subscription table is never poisoned")
                .running
                .remove(&id);
            let _ = out
                .send(end_line(id, "the app ended the subscription"))
                .await;
        });
        table.running.insert(id, task.abort_handle());
    }

    async fn stop(&self, id: u64, out: &mpsc::Sender<String>) -> Result<(), Error> {
        let task = self
            .inner
            .lock()
            .expect("the subscription table is never poisoned")
            .running
            .remove(&id)
            .ok_or_else(|| Error::not_found(format!("no subscription {id} on this connection")))?;
        task.abort();
        let _ = out.send(end_line(id, "unsubscribed")).await;
        Ok(())
    }

    fn stop_all(&self) {
        let mut table = self
            .inner
            .lock()
            .expect("the subscription table is never poisoned");
        for (_, task) in table.running.drain() {
            task.abort();
        }
    }
}
