//! The control server's [`Handler`]: every call runs on the application's
//! thread, as one job of a queue that thread drains between frames.
//!
//! The server calls the handler from its own tasks; a call sends its work
//! as a job and waits for the answer. The queue is drained by a task of the
//! application's foreground executor, which under the test scheduler is the
//! test's own thread: the same handler runs in the headless view tests.
//!
//! Window operations that make the window process messages (sizing,
//! moving, raising, capturing) read what they need on the application's
//! thread, then call the platform from the caller's thread, so the window's
//! thread is free to handle those messages (see `native`).
//!
//! Inputs, command runs and the operations that change what the window
//! shows answer once the window has painted their effect (see `settle`), so
//! a query that follows reads it.

use super::events::Hub;
use super::native::{self, Geometry};
use super::windows::{self, in_window, unavailable};
use super::{capture, input, report, settle};
use crate::profile::Profile;
use async_trait::async_trait;
use control::api::*;
use control::wire::Tree;
use control::{Error, ErrorCode, EventStream, Handler, Outcome};
use futures::StreamExt as _;
use futures::channel::{mpsc, oneshot};
use gpui_kit::{App, px, size};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

type Job = Box<dyn FnOnce(&mut App) + Send>;

/// How long `app.quit` waits before quitting, so its answer is sent first.
const QUIT_DELAY: Duration = Duration::from_millis(100);

pub struct Bridge {
    jobs: mpsc::UnboundedSender<Job>,
    profile: Option<Profile>,
    hub: Arc<Hub>,
}

impl Bridge {
    /// Starts draining the job queue on the application's thread.
    pub fn new(profile: Option<Profile>, hub: Arc<Hub>, cx: &mut App) -> Self {
        let (jobs, mut queue) = mpsc::unbounded::<Job>();
        cx.spawn(async move |cx| {
            while let Some(job) = queue.next().await {
                cx.update(|cx| job(cx));
            }
        })
        .detach();
        Self { jobs, profile, hub }
    }

    /// Runs `work` on the application's thread and waits for its answer.
    async fn on_app<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut App) -> Outcome<T> + Send + 'static,
    ) -> Outcome<T> {
        let (answer, answered) = oneshot::channel();
        self.jobs
            .unbounded_send(Box::new(move |cx| {
                let _ = answer.send(work(cx));
            }))
            .map_err(|_| unavailable("the application is closing"))?;
        answered
            .await
            .map_err(|_| unavailable("the application is closing"))?
    }

    /// Runs an input on the application's thread and answers once its
    /// window has painted a frame that shows it (see `settle`). A refused
    /// input waits too: it may have moved the pointer before it failed.
    async fn acting<T: Send + 'static>(
        &self,
        window: Option<WindowId>,
        work: impl FnOnce(&mut App) -> Outcome<T> + Send + 'static,
    ) -> Outcome<T> {
        let (outcome, painted) = self
            .on_app(move |cx| {
                let outcome = work(cx);
                Ok((outcome, settle::next_frame(window, cx)))
            })
            .await?;
        let _ = painted.await;
        outcome
    }

    /// Waits until the window has painted a frame rendered after this call,
    /// for what the platform changed (a size) rather than an input.
    async fn settled(&self, window: Option<WindowId>) {
        if let Ok(painted) = self
            .on_app(move |cx| Ok(settle::next_frame(window, cx)))
            .await
        {
            let _ = painted.await;
        }
    }

    async fn geometry(&self, window: Option<WindowId>) -> Outcome<Option<Geometry>> {
        self.on_app(move |cx| in_window(cx, window, |window, _| Ok(Geometry::of(window))))
            .await
    }

    async fn info(&self, window: Option<WindowId>) -> Outcome<WindowInfo> {
        self.on_app(move |cx| in_window(cx, window, |window, cx| Ok(windows::info(window, cx))))
            .await
    }
}

fn platform_error(error: std::io::Error) -> Error {
    if error.kind() == std::io::ErrorKind::Unsupported {
        Error::unsupported("this platform cannot do that to a window")
    } else {
        Error::internal(format!("the window refused: {error}"))
    }
}

fn no_native_window() -> Error {
    Error::unsupported("this window has no platform window to act on (a headless test window)")
}

#[async_trait]
impl Handler for Bridge {
    async fn app_info(&self) -> Outcome<AppInfo> {
        Ok(report::app_info(self.profile.as_ref()))
    }

    async fn app_quit(&self) -> Outcome<Empty> {
        self.on_app(|cx| {
            cx.spawn(async |cx| {
                cx.background_executor().timer(QUIT_DELAY).await;
                cx.update(|cx| cx.quit());
            })
            .detach();
            Ok(Empty {})
        })
        .await
    }

    async fn app_queue(&self) -> Outcome<Queue> {
        // On the windows' thread, between two of its messages.
        self.on_app(|_| {
            Ok(Queue {
                posted: native::posted_messages(),
            })
        })
        .await
    }

    async fn profile_paths(&self) -> Outcome<ProfilePaths> {
        report::profile_paths(self.profile.as_ref())
    }

    async fn window_list(&self) -> Outcome<WindowList> {
        self.on_app(|cx| {
            let windows = windows::open(cx)
                .into_iter()
                .filter_map(|handle| {
                    handle
                        .update(cx, |_, window, cx| windows::info(window, cx))
                        .ok()
                })
                .collect();
            Ok(WindowList { windows })
        })
        .await
    }

    async fn window_focus(&self, params: WindowParams) -> Outcome<Empty> {
        // The keyboard focus inside the application, never the system's.
        let geometry = self
            .on_app(move |cx| {
                in_window(cx, params.window, |window, cx| {
                    if window.focused(cx).is_none()
                        && let Some(root) = windows::root_focus(window, cx)
                    {
                        window.focus(&root, cx);
                    }
                    Ok(Geometry::of(window))
                })
            })
            .await?;
        if let Some(geometry) = geometry {
            native::raise(geometry.hwnd).map_err(platform_error)?;
        }
        self.settled(params.window).await;
        Ok(Empty {})
    }

    async fn window_resize(&self, params: ResizeParams) -> Outcome<WindowInfo> {
        let (width, height) = (params.width, params.height);
        let geometry = self
            .on_app(move |cx| {
                in_window(cx, params.window, |window, _| {
                    let geometry = Geometry::of(window);
                    if geometry.is_none() {
                        window.resize(size(px(width), px(height)));
                    }
                    Ok(geometry)
                })
            })
            .await?;
        if let Some(geometry) = geometry {
            native::resize(geometry, width, height).map_err(platform_error)?;
        }
        self.settled(params.window).await;
        self.info(params.window).await
    }

    async fn window_move(&self, params: MoveParams) -> Outcome<WindowInfo> {
        let geometry = self
            .geometry(params.window)
            .await?
            .ok_or_else(no_native_window)?;
        native::move_to(geometry, params.x, params.y).map_err(platform_error)?;
        self.info(params.window).await
    }

    async fn window_minimize(&self, params: WindowParams) -> Outcome<Empty> {
        let geometry = self
            .geometry(params.window)
            .await?
            .ok_or_else(no_native_window)?;
        native::minimize(geometry.hwnd);
        Ok(Empty {})
    }

    async fn window_maximize(&self, params: WindowParams) -> Outcome<Empty> {
        let geometry = self
            .geometry(params.window)
            .await?
            .ok_or_else(no_native_window)?;
        native::toggle_maximize(geometry.hwnd).map_err(platform_error)?;
        self.settled(params.window).await;
        Ok(Empty {})
    }

    async fn window_close(&self, params: WindowParams) -> Outcome<Empty> {
        self.on_app(move |cx| {
            in_window(cx, params.window, |window, _| {
                window.remove_window();
                Ok(Empty {})
            })
        })
        .await
    }

    /// Setting a scheme is the person's choice of that scheme, through the
    /// path a choice takes (`appearance::choose`); the answer waits for its
    /// crossfade to end, so a capture that follows shows the scheme whole.
    async fn window_scheme(&self, params: SchemeParams) -> Outcome<SchemeResult> {
        let faded = self
            .on_app(move |cx| {
                windows::find(cx, params.window)?;
                if let Some(scheme) = params.scheme {
                    let scheme = match scheme {
                        Scheme::Dark => ui::Scheme::Dark,
                        Scheme::Light => ui::Scheme::Light,
                    };
                    crate::appearance::choose(crate::appearance::Preference::of(scheme), cx);
                }
                Ok(crate::appearance::settled(cx))
            })
            .await?;
        let _ = faded.await;
        self.acting(params.window, move |cx| {
            windows::find(cx, params.window)?;
            Ok(SchemeResult {
                scheme: windows::scheme(cx),
            })
        })
        .await
    }

    async fn ui_snapshot(&self, window: Option<WindowId>) -> Outcome<Tree> {
        self.on_app(move |cx| input::snapshot(cx, window)).await
    }

    async fn ui_click(&self, params: ClickParams) -> Outcome<Pointed> {
        self.acting(params.window, move |cx| input::click(cx, params))
            .await
    }

    async fn ui_hover(&self, params: HoverParams) -> Outcome<Pointed> {
        self.acting(params.window, move |cx| input::hover(cx, params))
            .await
    }

    async fn ui_press(&self, params: PressParams) -> Outcome<Pointed> {
        self.acting(params.window, move |cx| input::press_button(cx, params))
            .await
    }

    async fn ui_release(&self, params: ReleaseParams) -> Outcome<Pointed> {
        self.acting(params.window, move |cx| input::release_button(cx, params))
            .await
    }

    async fn ui_drag(&self, params: DragParams) -> Outcome<Dragged> {
        self.acting(params.window, move |cx| input::drag(cx, params))
            .await
    }

    async fn ui_scroll(&self, params: ScrollParams) -> Outcome<Pointed> {
        self.acting(params.window, move |cx| input::scroll(cx, params))
            .await
    }

    async fn ui_drop(&self, params: DropParams) -> Outcome<Pointed> {
        self.acting(params.window, move |cx| input::file_drop(cx, params))
            .await
    }

    async fn ui_focus(&self, params: FocusParams) -> Outcome<Empty> {
        self.acting(params.window, move |cx| input::focus(cx, params))
            .await?;
        Ok(Empty {})
    }

    async fn ui_key(&self, params: KeyParams) -> Outcome<Empty> {
        let window = params.window;
        let mut keystrokes = self
            .on_app(move |cx| input::keystrokes(cx, &params))
            .await?;
        // Each keystroke is a job of its own, so a turn of its own, as the
        // platform delivers a person's keys: what one starts, such as a
        // field's change event, is handled before the next arrives. The last
        // answers once the window shows it.
        let last = keystrokes.pop();
        for keystroke in keystrokes {
            self.on_app(move |cx| input::key(cx, window, keystroke))
                .await?;
        }
        match last {
            Some(keystroke) => {
                self.acting(window, move |cx| input::key(cx, window, keystroke))
                    .await?
            }
            None => {
                self.acting(window, move |cx| windows::find(cx, window).map(|_| ()))
                    .await?
            }
        }
        Ok(Empty {})
    }

    async fn ui_type(&self, params: TypeParams) -> Outcome<Empty> {
        self.acting(params.window, move |cx| input::type_text(cx, params))
            .await?;
        Ok(Empty {})
    }

    async fn ui_screenshot(&self, params: ScreenshotParams) -> Outcome<Screenshot> {
        let id = params.id.clone();
        let (geometry, crop, game) = self
            .on_app(move |cx| {
                let game =
                    crate::shell::live::shown_game_window(cx).map(crate::remote::native::Hwnd);
                in_window(cx, params.window, |window, _| {
                    let crop = match &id {
                        Some(id) => {
                            let tree = input::wire_tree(window);
                            let (_, node) = control::query::locate(&tree, &Target::Id(id.clone()))?;
                            node.map(|node| node.bounds)
                        }
                        None => None,
                    };
                    Ok((Geometry::of(window), crop, game))
                })
            })
            .await?;
        let geometry = geometry.ok_or_else(no_native_window)?;
        let image = capture::window_with_game(geometry.hwnd, game).map_err(|error| {
            Error::new(
                ErrorCode::Unavailable,
                format!("the window could not be captured: {error}"),
            )
        })?;
        let image = match crop {
            Some(bounds) => {
                let device = |logical: f32| (logical * geometry.scale).round() as i64;
                image
                    .crop(
                        device(bounds.x),
                        device(bounds.y),
                        device(bounds.width),
                        device(bounds.height),
                    )
                    .ok_or_else(|| {
                        Error::new(
                            ErrorCode::NotVisible,
                            "the element lies outside the capture",
                        )
                    })?
            }
            None => image,
        };
        Ok(Screenshot {
            width: image.width,
            height: image.height,
            scale_factor: geometry.scale,
            png: image.png().map_err(Error::internal)?,
        })
    }

    async fn command_list(&self, params: CommandListParams) -> Outcome<CommandList> {
        self.on_app(move |cx| report::command_list(cx, params))
            .await
    }

    async fn command_run(&self, params: CommandRunParams) -> Outcome<Empty> {
        self.acting(params.window, move |cx| report::command_run(cx, params))
            .await?;
        Ok(Empty {})
    }

    async fn state(&self) -> Outcome<Value> {
        self.on_app(report::state).await
    }

    async fn events_subscribe(&self, params: SubscribeParams) -> Outcome<EventStream> {
        Ok(self.hub.subscribe(params))
    }

    async fn log_tail(&self, params: LogTailParams) -> Outcome<LogTail> {
        report::log_tail(self.profile.as_ref(), params)
    }

    async fn perf_sample(&self, params: PerfParams) -> Outcome<PerfSample> {
        self.on_app(move |cx| report::perf_sample(cx, params)).await
    }
}
