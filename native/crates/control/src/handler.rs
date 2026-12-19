//! What the app implements to be controlled.
//!
//! The server calls the [`Handler`] from its own tasks on a Tokio runtime;
//! the app forwards each call to the thread that owns its windows and
//! answers when the work is done there. Calls of one connection arrive one
//! at a time, in the order the client sent them; calls of different
//! connections may overlap.
//!
//! The server answers `auth`, `ui.tree`, `ui.find`, `ui.get`, `ui.wait`,
//! `state.get` (path selection) and the subscription bookkeeping itself,
//! from [`Handler::ui_snapshot`], [`Handler::state`] and
//! [`Handler::events_subscribe`], so their semantics live in this crate.
//!
//! Errors use the codes of [`ErrorCode`](crate::ErrorCode): an unknown window,
//! element or command is `not_found`, an element outside the window
//! `not_visible` (see [`crate::query::locate`]), a command that cannot run
//! now `disabled`, a bad argument `invalid_params`, and a method this build
//! cannot serve yet `unsupported`.

use crate::api::*;
use crate::protocol::{Error, ErrorCode};
use crate::wire::Tree;
use async_trait::async_trait;
use serde_json::Value;
use tokio::sync::mpsc;

/// The result of a handler call.
pub type Outcome<T> = Result<T, Error>;

/// The events of one subscription. The server forwards them until the app
/// drops the sender (the subscription ends) or the client leaves or
/// unsubscribes (the receiver is dropped, and `send` starts failing). The app
/// should send with `try_send` on a bounded channel, so a client that does
/// not read cannot hold the app back; a full channel drops the event.
pub type EventStream = mpsc::Receiver<Event>;

/// The app side of every method the server does not answer itself.
///
/// `window: None` in any parameter means the app's main window.
#[async_trait]
pub trait Handler: Send + Sync + 'static {
    /// `app.info`. [`AppInfo::current`] fills in the process.
    async fn app_info(&self) -> Outcome<AppInfo>;

    /// `app.quit`: answer first, then quit, so the client gets its reply.
    async fn app_quit(&self) -> Outcome<Empty>;

    /// `app.queue`, read on the thread that owns the windows. An app with
    /// no message queue of its own says so.
    async fn app_queue(&self) -> Outcome<Queue> {
        Err(Error::new(
            ErrorCode::Unsupported,
            "this app has no message queue to report",
        ))
    }

    /// `profile.paths`.
    async fn profile_paths(&self) -> Outcome<ProfilePaths>;

    /// `window.list`.
    async fn window_list(&self) -> Outcome<WindowList>;

    /// `window.focus`.
    async fn window_focus(&self, params: WindowParams) -> Outcome<Empty>;

    /// `window.resize`: the window's state after the change.
    async fn window_resize(&self, params: ResizeParams) -> Outcome<WindowInfo>;

    /// `window.move`: the window's state after the change.
    async fn window_move(&self, params: MoveParams) -> Outcome<WindowInfo>;

    /// `window.minimize`.
    async fn window_minimize(&self, params: WindowParams) -> Outcome<Empty>;

    /// `window.maximize`: toggles between maximized and restored.
    async fn window_maximize(&self, params: WindowParams) -> Outcome<Empty>;

    /// `window.close`.
    async fn window_close(&self, params: WindowParams) -> Outcome<Empty>;

    /// `window.scheme`: sets the scheme when one is given; answers the
    /// scheme in effect afterwards.
    async fn window_scheme(&self, params: SchemeParams) -> Outcome<SchemeResult>;

    /// The automation tree of a window's last completed frame, whole
    /// (`ui::automation::snapshot`). Feeds `ui.tree`, `ui.find`, `ui.get`
    /// and `ui.wait`, which may call it every few milliseconds while waiting.
    async fn ui_snapshot(&self, window: Option<WindowId>) -> Outcome<Tree>;

    /// `ui.click`, through `Window::dispatch_event`: a move to the target,
    /// then `count` presses and releases with increasing click counts.
    async fn ui_click(&self, params: ClickParams) -> Outcome<Pointed>;

    /// `ui.hover`: a pointer move to the target.
    async fn ui_hover(&self, params: HoverParams) -> Outcome<Pointed>;

    /// `ui.press`: a move to the target and a press.
    async fn ui_press(&self, params: PressParams) -> Outcome<Pointed>;

    /// `ui.release`: a release, after a move when a target is given.
    async fn ui_release(&self, params: ReleaseParams) -> Outcome<Pointed>;

    /// `ui.drag`: press at `from`, `steps` moves with the button held, release at `to`.
    async fn ui_drag(&self, params: DragParams) -> Outcome<Dragged>;

    /// `ui.scroll`: a move to the target and a wheel event.
    async fn ui_scroll(&self, params: ScrollParams) -> Outcome<Pointed>;

    /// `ui.drop`: files from the file manager dragged over the target and
    /// dropped there, as the platform reports them. An app that takes no
    /// files says so.
    async fn ui_drop(&self, params: DropParams) -> Outcome<Pointed> {
        let _ = params;
        Err(Error::new(
            ErrorCode::Unsupported,
            "this app takes no files dropped on its window",
        ))
    }

    /// `ui.focus`.
    async fn ui_focus(&self, params: FocusParams) -> Outcome<Empty>;

    /// `ui.key`: each keystroke through `Window::dispatch_keystroke`.
    /// The keystrokes were checked with [`crate::keys::validate`].
    async fn ui_key(&self, params: KeyParams) -> Outcome<Empty>;

    /// `ui.type`: the text through the focused element's input handler,
    /// line breaks included.
    async fn ui_type(&self, params: TypeParams) -> Outcome<Empty>;

    /// `ui.screenshot`: a PNG of the window's content, or of one element's
    /// bounds; it must work while the window is covered by another.
    async fn ui_screenshot(&self, params: ScreenshotParams) -> Outcome<Screenshot>;

    /// `command.list`.
    async fn command_list(&self, params: CommandListParams) -> Outcome<CommandList>;

    /// `command.run`: through the same dispatch as a click or a chord.
    async fn command_run(&self, params: CommandRunParams) -> Outcome<Empty>;

    /// The whole app state as JSON, with the sections `sessions`, `panes`,
    /// `drafts`, `connection`, `settings`, `inbox` and `notices`. Feeds
    /// `state.get` and the `app_state` condition of `ui.wait`.
    async fn state(&self) -> Outcome<Value>;

    /// `events.subscribe`: a new stream of the events of these topics.
    async fn events_subscribe(&self, params: SubscribeParams) -> Outcome<EventStream>;

    /// `log.tail`. [`LogLine::parse_log`] reads the app's log file format.
    async fn log_tail(&self, params: LogTailParams) -> Outcome<LogTail>;

    /// `perf.sample`. [`FrameStats::from_durations`] summarizes frame times.
    async fn perf_sample(&self, params: PerfParams) -> Outcome<PerfSample>;
}
