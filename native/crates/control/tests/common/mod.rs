//! A handler with canned answers that records every call, and a server
//! started on a temporary profile.

// Each test binary uses a different part of this module.
#![allow(dead_code)]

use async_trait::async_trait;
use control::api::*;
use control::query::locate;
use control::wire::{Node, Rect, Role, Tree, TreeNode};
use control::{Error, ErrorCode, EventStream, Handler, Outcome, Server, ServerOptions};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

pub const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];

pub fn node(
    id: &str,
    role: Role,
    label: &str,
    parent: Option<&str>,
    depth: usize,
    y: f32,
) -> TreeNode {
    TreeNode {
        node: Node::new(id, role, label),
        bounds: Rect {
            x: 0.,
            y,
            width: 200.,
            height: 20.,
        },
        parent: parent.map(str::to_string),
        depth,
    }
}

pub fn sample_tree() -> Tree {
    let mut row = node(
        "sidebar.row.s1",
        Role::Row,
        "Fix the build",
        Some("sidebar"),
        1,
        40.,
    );
    row.node.states.selected = true;
    row.node.command = Some("chat.open".into());
    Tree {
        nodes: vec![
            node("sidebar", Role::Region, "Chats", None, 0, 0.),
            node(
                "sidebar.search",
                Role::IconButton,
                "Search",
                Some("sidebar"),
                1,
                10.,
            ),
            row,
            node("pane.1", Role::Region, "Pane", None, 0, 100.),
            node(
                "pane.1.composer.input",
                Role::TextField,
                "Message",
                Some("pane.1"),
                1,
                120.,
            ),
        ],
        conflicts: Vec::new(),
    }
}

/// What a subscription does with its events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Streaming {
    /// Sends the events, then ends the subscription.
    ThenEnd,
    /// Sends the events, then waits until the client is gone.
    ThenHold,
}

pub struct Mock {
    pub profile: PathBuf,
    calls: Mutex<Vec<(String, Value)>>,
    pub tree: Mutex<Tree>,
    pub state: Mutex<Value>,
    pub events: Mutex<Vec<Event>>,
    pub streaming: Mutex<Streaming>,
    /// Subscriptions whose client went away, as the app sees it.
    pub closed_streams: Arc<AtomicUsize>,
    pub screenshot_bytes: AtomicUsize,
    pub quit: AtomicBool,
}

impl Mock {
    pub fn new(profile: &Path) -> Arc<Self> {
        Arc::new(Self {
            profile: profile.to_path_buf(),
            calls: Mutex::new(Vec::new()),
            tree: Mutex::new(sample_tree()),
            state: Mutex::new(json!({
                "connection": {"status": "connected"},
                "panes": [{"chat": {"session": "s1"}, "draft": ""}]
            })),
            events: Mutex::new(vec![
                Event::Notice {
                    id: Some("saved".into()),
                    level: NoticeLevel::Info,
                    text: "Saved".into(),
                },
                Event::Log(LogLine {
                    time: "2026-12-10T02:30:00.123Z".into(),
                    level: LogLevel::Warn,
                    target: "desktop".into(),
                    message: "slow frame".into(),
                }),
                Event::Tree {
                    window: WindowId(1),
                },
            ]),
            streaming: Mutex::new(Streaming::ThenEnd),
            closed_streams: Arc::new(AtomicUsize::new(0)),
            screenshot_bytes: AtomicUsize::new(64),
            quit: AtomicBool::new(false),
        })
    }

    fn record(&self, method: &str, params: impl Serialize) {
        self.calls
            .lock()
            .unwrap()
            .push((method.into(), serde_json::to_value(params).unwrap()));
    }

    /// The parameters of every call of a method, in order.
    pub fn calls_of(&self, method: &str) -> Vec<Value> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(name, _)| name == method)
            .map(|(_, params)| params.clone())
            .collect()
    }

    fn window(&self, window: Option<WindowId>) -> Outcome<WindowId> {
        match window {
            None | Some(WindowId(1)) => Ok(WindowId(1)),
            Some(other) => Err(Error::not_found(format!("no window {other}"))),
        }
    }

    fn info(&self, bounds: Rect) -> WindowInfo {
        WindowInfo {
            id: WindowId(1),
            title: "Test app".into(),
            bounds,
            scale_factor: 1.5,
            active: true,
            maximized: false,
            fullscreen: false,
            scheme: Scheme::Dark,
        }
    }

    fn point(&self, target: &Target) -> Outcome<Pointed> {
        let tree = self.tree.lock().unwrap();
        let (point, node) = locate(&tree, target)?;
        Ok(Pointed {
            x: point.x,
            y: point.y,
            id: node.map(|node| node.id.clone()),
        })
    }
}

#[async_trait]
impl Handler for Mock {
    async fn app_info(&self) -> Outcome<AppInfo> {
        self.record("app.info", Empty {});
        Ok(AppInfo::current(
            "Test app",
            "9.9.9",
            Some(self.profile.clone()),
        ))
    }

    async fn app_quit(&self) -> Outcome<Empty> {
        self.record("app.quit", Empty {});
        self.quit.store(true, Ordering::SeqCst);
        Ok(Empty {})
    }

    async fn profile_paths(&self) -> Outcome<ProfilePaths> {
        self.record("profile.paths", Empty {});
        Ok(ProfilePaths::new(&self.profile)
            .file("log", self.profile.join("logs").join("desktop.log")))
    }

    async fn window_list(&self) -> Outcome<WindowList> {
        self.record("window.list", Empty {});
        Ok(WindowList {
            windows: vec![self.info(Rect {
                x: 10.,
                y: 20.,
                width: 1320.,
                height: 860.,
            })],
        })
    }

    async fn window_focus(&self, params: WindowParams) -> Outcome<Empty> {
        self.record("window.focus", params);
        self.window(params.window).map(|_| Empty {})
    }

    async fn window_resize(&self, params: ResizeParams) -> Outcome<WindowInfo> {
        self.record("window.resize", params);
        self.window(params.window)?;
        Ok(self.info(Rect {
            x: 10.,
            y: 20.,
            width: params.width,
            height: params.height,
        }))
    }

    async fn window_move(&self, params: MoveParams) -> Outcome<WindowInfo> {
        self.record("window.move", params);
        self.window(params.window)?;
        Ok(self.info(Rect {
            x: params.x,
            y: params.y,
            width: 1320.,
            height: 860.,
        }))
    }

    async fn window_minimize(&self, params: WindowParams) -> Outcome<Empty> {
        self.record("window.minimize", params);
        self.window(params.window).map(|_| Empty {})
    }

    async fn window_maximize(&self, params: WindowParams) -> Outcome<Empty> {
        self.record("window.maximize", params);
        self.window(params.window).map(|_| Empty {})
    }

    async fn window_close(&self, params: WindowParams) -> Outcome<Empty> {
        self.record("window.close", params);
        self.window(params.window).map(|_| Empty {})
    }

    async fn window_scheme(&self, params: SchemeParams) -> Outcome<SchemeResult> {
        self.record("window.scheme", params);
        Ok(SchemeResult {
            scheme: params.scheme.unwrap_or_default(),
        })
    }

    async fn ui_snapshot(&self, window: Option<WindowId>) -> Outcome<Tree> {
        self.window(window)?;
        Ok(self.tree.lock().unwrap().clone())
    }

    async fn ui_click(&self, params: ClickParams) -> Outcome<Pointed> {
        self.record("ui.click", &params);
        self.point(&params.target)
    }

    async fn ui_hover(&self, params: HoverParams) -> Outcome<Pointed> {
        self.record("ui.hover", &params);
        self.point(&params.target)
    }

    async fn ui_press(&self, params: PressParams) -> Outcome<Pointed> {
        self.record("ui.press", &params);
        self.point(&params.target)
    }

    async fn ui_release(&self, params: ReleaseParams) -> Outcome<Pointed> {
        self.record("ui.release", &params);
        match &params.target {
            Some(target) => self.point(target),
            None => Ok(Pointed {
                x: 0.,
                y: 0.,
                id: None,
            }),
        }
    }

    async fn ui_drag(&self, params: DragParams) -> Outcome<Dragged> {
        self.record("ui.drag", &params);
        Ok(Dragged {
            from: self.point(&params.from)?,
            to: self.point(&params.to)?,
        })
    }

    async fn ui_scroll(&self, params: ScrollParams) -> Outcome<Pointed> {
        self.record("ui.scroll", &params);
        self.point(&params.target)
    }

    async fn ui_focus(&self, params: FocusParams) -> Outcome<Empty> {
        self.record("ui.focus", &params);
        let tree = self.tree.lock().unwrap();
        control::query::get(&tree, &params.id).map(|_| Empty {})
    }

    async fn ui_key(&self, params: KeyParams) -> Outcome<Empty> {
        self.record("ui.key", &params);
        Ok(Empty {})
    }

    async fn ui_type(&self, params: TypeParams) -> Outcome<Empty> {
        self.record("ui.type", &params);
        Ok(Empty {})
    }

    async fn ui_screenshot(&self, params: ScreenshotParams) -> Outcome<Screenshot> {
        self.record("ui.screenshot", &params);
        let size = self.screenshot_bytes.load(Ordering::SeqCst);
        let mut png = PNG_SIGNATURE.to_vec();
        png.extend((0..size.saturating_sub(8)).map(|index| (index % 251) as u8));
        Ok(Screenshot {
            width: 40,
            height: 30,
            scale_factor: 1.5,
            png,
        })
    }

    async fn command_list(&self, params: CommandListParams) -> Outcome<CommandList> {
        self.record("command.list", params);
        let commands = vec![
            CommandInfo {
                id: "split.toggle".into(),
                title: "Split view".into(),
                keys: vec!["ctrl-\\".into()],
                hint: Some("Ctrl+\\".into()),
                scope: "window".into(),
                params: Vec::new(),
                surfaces: vec!["menu".into()],
                enabled: true,
                reason: None,
            },
            CommandInfo {
                id: "chat.new".into(),
                title: "New chat".into(),
                keys: vec!["ctrl-n".into()],
                hint: Some("Ctrl+N".into()),
                scope: "window".into(),
                params: Vec::new(),
                surfaces: Vec::new(),
                enabled: false,
                reason: Some("There is no project to start a chat in yet.".into()),
            },
        ];
        Ok(CommandList {
            commands: commands
                .into_iter()
                .filter(|command| command.enabled || !params.enabled_only)
                .collect(),
        })
    }

    async fn command_run(&self, params: CommandRunParams) -> Outcome<Empty> {
        self.record("command.run", &params);
        match params.id.as_str() {
            "split.toggle" | "chat.open" => Ok(Empty {}),
            "chat.new" => Err(Error::new(
                ErrorCode::Disabled,
                "There is no project to start a chat in yet.",
            )),
            other => Err(Error::not_found(format!("no command `{other}`"))),
        }
    }

    async fn state(&self) -> Outcome<Value> {
        Ok(self.state.lock().unwrap().clone())
    }

    async fn events_subscribe(&self, params: SubscribeParams) -> Outcome<EventStream> {
        self.record("events.subscribe", &params);
        let events = self.events.lock().unwrap().clone();
        let streaming = *self.streaming.lock().unwrap();
        let (sender, receiver) = mpsc::channel(64);
        let closed_streams = self.closed_streams.clone();
        tokio::spawn(async move {
            for event in events {
                if sender.send(event).await.is_err() {
                    return;
                }
            }
            if streaming == Streaming::ThenHold {
                sender.closed().await;
                closed_streams.fetch_add(1, Ordering::SeqCst);
            }
        });
        Ok(receiver)
    }

    async fn log_tail(&self, params: LogTailParams) -> Outcome<LogTail> {
        self.record("log.tail", params);
        let text = "2026-12-10T02:30:00.123Z INFO  desktop: started\n\
                    2026-12-10T02:30:01.000Z WARN  desktop: slow frame\n\
                    2026-12-10T02:30:02.000Z ERROR desktop: panicked\nbacktrace line\n";
        let mut lines = LogLine::parse_log(text);
        if let Some(level) = params.level {
            lines.retain(|line| line.level.at_least(level));
        }
        let skip = lines.len().saturating_sub(params.lines);
        Ok(LogTail {
            lines: lines.split_off(skip),
        })
    }

    async fn perf_sample(&self, params: PerfParams) -> Outcome<PerfSample> {
        self.record("perf.sample", params);
        Ok(PerfSample {
            uptime_ms: 12_000,
            period_ms: 4_000,
            frames: FrameStats::from_durations(&[4., 5., 6., 16.]),
            memory: Memory {
                resident_bytes: Some(200 * 1_048_576),
                private_bytes: None,
            },
            lists: [("sidebar.rows".to_string(), 4096)].into(),
        })
    }
}

/// A server on a new temporary profile, answering through `mock`.
pub async fn start_with(
    configure: impl FnOnce(&mut ServerOptions),
) -> (Server, Arc<Mock>, tempfile::TempDir) {
    let directory = tempfile::tempdir().unwrap();
    let profile = directory.path().join("profile");
    let mock = Mock::new(&profile);
    let mut options = ServerOptions::new(&profile, "9.9.9");
    configure(&mut options);
    let server = Server::start(mock.clone(), options).await.unwrap();
    (server, mock, directory)
}

pub async fn start() -> (Server, Arc<Mock>, tempfile::TempDir) {
    start_with(|_| {}).await
}

/// Waits for a condition the server reaches on its own, such as a closed stream.
pub async fn eventually(mut condition: impl FnMut() -> bool) -> bool {
    for _ in 0..200 {
        if condition() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    condition()
}
