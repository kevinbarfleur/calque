//! The command line: one subcommand per method, named after it (`ui.click`)
//! with a short alias (`click`), and how each maps to a request.

use clap::{Args, Parser, Subcommand};
use control::api::*;
use control::discovery::PROFILE_VARIABLE;
use control::methods::{self as m, Method};
use control::wire::{Role, StateFlag};
use serde::Serialize;
use serde_json::{Map, Value};
use std::path::PathBuf;

pub const EXIT_CODES: &str = "\
Exit codes:
  0  success
  1  the app refused or failed the request (unknown element, disabled command, internal error)
  2  usage error: bad arguments, or parameters the app rejected
  3  no instance, connection lost, or authentication refused
  4  timeout: a wait whose condition did not hold, or no answer in time";

#[derive(Debug, Parser)]
#[command(
    name = "appctl",
    version,
    about = "Drive and inspect a running instance of the desktop app through its local control endpoint.",
    after_help = EXIT_CODES,
    propagate_version = true
)]
pub struct Cli {
    #[command(flatten)]
    pub global: Global,
    #[command(subcommand)]
    pub command: Operation,
}

#[derive(Debug, Args)]
pub struct Global {
    /// Profile directory of the instance; defaults to the app's own profile.
    #[arg(long, global = true, env = PROFILE_VARIABLE, value_name = "DIR")]
    pub profile: Option<PathBuf>,
    /// Connect to this endpoint (named pipe or socket path) instead of reading the profile's control.json.
    #[arg(long, global = true, value_name = "ENDPOINT")]
    pub endpoint: Option<String>,
    /// Token for --endpoint.
    #[arg(
        long,
        global = true,
        env = "LEVELSMITH_CONTROL_TOKEN",
        hide_env_values = true,
        value_name = "TOKEN"
    )]
    pub token: Option<String>,
    /// Print results as JSON.
    #[arg(long, global = true)]
    pub json: bool,
    /// The window to act on; the main window by default.
    #[arg(long, global = true, value_name = "ID")]
    pub window: Option<u64>,
    /// Longest wait for an answer, in milliseconds.
    #[arg(long, global = true, default_value_t = 30_000, value_name = "MS")]
    pub request_timeout: u64,
}

/// One subcommand per method, plus `launch` and `call`.
#[derive(Debug, Subcommand)]
pub enum Operation {
    /// Start an isolated instance on a profile directory and wait until it can be driven.
    Launch(LaunchArgs),
    /// Call any method with JSON parameters and print the raw result.
    Call {
        method: String,
        /// The parameters as a JSON object.
        params: Option<String>,
    },
    /// Name, version, process and profile of the instance.
    #[command(name = "app.info", visible_alias = "info")]
    AppInfo,
    /// Quit the app.
    #[command(name = "app.quit", visible_alias = "quit")]
    AppQuit,
    /// Whether the app's thread still holds posted messages.
    #[command(name = "app.queue", visible_alias = "queue")]
    AppQueue,
    /// The profile directory and its files.
    #[command(name = "profile.paths", visible_alias = "paths")]
    ProfilePaths,
    /// Every window.
    #[command(name = "window.list", visible_alias = "windows")]
    WindowList,
    /// Bring the window to the front.
    #[command(name = "window.focus")]
    WindowFocus,
    /// Resize the window's content.
    #[command(name = "window.resize")]
    WindowResize { width: f32, height: f32 },
    /// Move the window on the screen.
    #[command(name = "window.move", allow_negative_numbers = true)]
    WindowMove { x: f32, y: f32 },
    /// Minimize the window.
    #[command(name = "window.minimize")]
    WindowMinimize,
    /// Maximize the window, or restore it.
    #[command(name = "window.maximize")]
    WindowMaximize,
    /// Close the window.
    #[command(name = "window.close")]
    WindowClose,
    /// Print the colour scheme, or set it.
    #[command(name = "window.scheme", visible_alias = "scheme")]
    WindowScheme { scheme: Option<Scheme> },
    /// The automation tree, whole or filtered (ancestors of matches kept).
    #[command(name = "ui.tree", visible_alias = "tree")]
    UiTree(QueryArgs),
    /// The nodes that match, in tree order.
    #[command(name = "ui.find", visible_alias = "find")]
    UiFind(QueryArgs),
    /// One node by id.
    #[command(name = "ui.get", visible_alias = "get")]
    UiGet { id: String },
    /// Click an element (by id) or a window point (@x,y).
    #[command(name = "ui.click", visible_alias = "click")]
    UiClick {
        target: Target,
        #[command(flatten)]
        pointer: PointerArgs,
        /// 2 for a double click, 3 for a triple click.
        #[arg(long, default_value_t = 1)]
        count: u32,
    },
    /// Move the pointer over an element or a point.
    #[command(name = "ui.hover", visible_alias = "hover")]
    UiHover {
        target: Target,
        #[arg(long, value_name = "LIST")]
        modifiers: Option<Modifiers>,
    },
    /// Press a mouse button without releasing it.
    #[command(name = "ui.press", visible_alias = "press")]
    UiPress {
        target: Target,
        #[command(flatten)]
        pointer: PointerArgs,
    },
    /// Release a pressed button, where the pointer is or over a target.
    #[command(name = "ui.release", visible_alias = "release")]
    UiRelease {
        target: Option<Target>,
        #[command(flatten)]
        pointer: PointerArgs,
    },
    /// Drag from one target to another.
    #[command(name = "ui.drag", visible_alias = "drag")]
    UiDrag {
        from: Target,
        to: Target,
        #[command(flatten)]
        pointer: PointerArgs,
        /// Pointer moves between the press and the release.
        #[arg(long, default_value_t = 10)]
        steps: u32,
    },
    /// Turn the wheel over a target; positive --dy scrolls the content up.
    #[command(
        name = "ui.scroll",
        visible_alias = "scroll",
        allow_negative_numbers = true
    )]
    UiScroll {
        target: Target,
        #[arg(long, default_value_t = 0.)]
        dx: f32,
        #[arg(long, default_value_t = 0.)]
        dy: f32,
        /// Amounts are lines, not pixels.
        #[arg(long)]
        lines: bool,
        #[arg(long, value_name = "LIST")]
        modifiers: Option<Modifiers>,
    },
    /// Drag files from the file manager over a target and drop them there.
    #[command(name = "ui.drop", visible_alias = "drop")]
    UiDrop {
        target: Target,
        /// The files dragged, as absolute paths.
        paths: Vec<String>,
        /// Only drag them over the target, without dropping.
        #[arg(long, conflicts_with = "leave")]
        hover: bool,
        /// The files dragged over the window leave it without a drop.
        #[arg(long)]
        leave: bool,
    },
    /// Give the keyboard to an element.
    #[command(name = "ui.focus", visible_alias = "focus")]
    UiFocus { id: String },
    /// Press keystrokes in order, such as ctrl-k escape shift-tab.
    #[command(name = "ui.key", visible_alias = "key")]
    UiKey {
        #[arg(required = true, value_parser = parse_keystroke, allow_hyphen_values = true)]
        keys: Vec<String>,
    },
    /// Type text into the focused element (or the one --into names).
    #[command(name = "ui.type", visible_alias = "type")]
    UiType {
        #[arg(
            required_unless_present = "stdin",
            conflicts_with = "stdin",
            allow_hyphen_values = true
        )]
        text: Option<String>,
        /// Read the text from standard input, line breaks included.
        #[arg(long)]
        stdin: bool,
        /// Focus this element first.
        #[arg(long, value_name = "ID")]
        into: Option<String>,
    },
    /// Wait until a condition holds, instead of sleeping.
    #[command(name = "ui.wait", visible_alias = "wait")]
    UiWait(WaitArgs),
    /// Capture the window, or one element, as PNG.
    #[command(name = "ui.screenshot", visible_alias = "screenshot")]
    UiScreenshot {
        /// The file to write.
        #[arg(long, value_name = "FILE")]
        out: PathBuf,
        /// Crop to this element.
        #[arg(long, value_name = "ID")]
        id: Option<String>,
    },
    /// The command table.
    #[command(name = "command.list", visible_alias = "commands")]
    CommandList {
        /// Only commands that can run now.
        #[arg(long)]
        enabled: bool,
    },
    /// Run a command of the table.
    #[command(name = "command.run", visible_alias = "run")]
    CommandRun {
        id: String,
        /// An argument as name=value; repeat for several.
        #[arg(long = "arg", value_name = "NAME=VALUE", value_parser = parse_argument)]
        args: Vec<(String, String)>,
    },
    /// The app state, or the part at a path (dotted or /pointer).
    #[command(name = "state.get", visible_alias = "state")]
    StateGet { path: Option<String> },
    /// Print events as they happen.
    #[command(name = "events.subscribe", visible_alias = "events")]
    EventsSubscribe {
        /// tree, notice, agent, command or log; every topic by default.
        #[arg(long = "topic", value_name = "TOPIC")]
        topics: Vec<Topic>,
        /// Stop after this many events.
        #[arg(long)]
        count: Option<usize>,
        /// Stop after this many milliseconds.
        #[arg(long = "for", value_name = "MS")]
        duration: Option<u64>,
    },
    /// The last records of the app log.
    #[command(name = "log.tail", visible_alias = "logs")]
    LogTail {
        #[arg(short = 'n', long, default_value_t = 50)]
        lines: usize,
        /// Only records at least this severe: error, warn, info, debug, trace.
        #[arg(long)]
        level: Option<LogLevel>,
    },
    /// Frame times, memory and list sizes.
    #[command(name = "perf.sample", visible_alias = "perf")]
    PerfSample {
        /// Start a new measurement period afterwards.
        #[arg(long)]
        reset: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Args)]
pub struct LaunchArgs {
    /// The desktop executable; defaults to the one beside appctl.
    #[arg(long, value_name = "PATH")]
    pub exe: Option<PathBuf>,
    /// Agent server the instance uses instead of discovering one.
    #[arg(long, value_name = "URL")]
    pub agent_url: Option<String>,
    /// Password of the --agent-url server.
    #[arg(long, value_name = "TOKEN", requires = "agent_url")]
    pub agent_token: Option<String>,
    /// Open the window without taking the keyboard from the application in use.
    #[arg(long)]
    pub background: bool,
    /// Longest wait for the instance to answer, in milliseconds.
    #[arg(long, default_value_t = 30_000, value_name = "MS")]
    pub timeout: u64,
}

#[derive(Clone, Debug, Default, Args)]
pub struct QueryArgs {
    /// Only this node and its descendants.
    #[arg(long, value_name = "ID")]
    pub root: Option<String>,
    /// The node with exactly this id.
    #[arg(long, value_name = "ID")]
    pub id: Option<String>,
    /// Nodes whose id starts with this.
    #[arg(long, value_name = "PREFIX")]
    pub prefix: Option<String>,
    /// Nodes of this role; repeat for any of several.
    #[arg(long, value_name = "ROLE")]
    pub role: Vec<Role>,
    /// A state flag that is set, or FLAG=false for clear; repeat for several.
    #[arg(long, value_name = "FLAG[=BOOL]", value_parser = parse_state)]
    pub state: Vec<(StateFlag, bool)>,
    /// Text the label, value or description contains (case-sensitive).
    #[arg(long)]
    pub text: Option<String>,
    /// Levels below the root to include.
    #[arg(long)]
    pub depth: Option<usize>,
    /// At most this many matches.
    #[arg(long)]
    pub limit: Option<usize>,
}

impl QueryArgs {
    fn query(&self, window: Option<WindowId>) -> Query {
        Query {
            window,
            root: self.root.clone(),
            id: self.id.clone(),
            id_prefix: self.prefix.clone(),
            role: self.role.clone(),
            states: self.state.iter().copied().collect(),
            text: self.text.clone(),
            max_depth: self.depth,
            limit: self.limit,
        }
    }
}

#[derive(Clone, Debug, Default, Args)]
pub struct PointerArgs {
    /// left, right, middle, back (the fourth button) or forward (the fifth).
    #[arg(long, default_value = "left")]
    pub button: MouseButton,
    /// Keys held, such as ctrl,shift.
    #[arg(long, value_name = "LIST")]
    pub modifiers: Option<Modifiers>,
}

#[derive(Clone, Debug, Args)]
pub struct WaitArgs {
    /// The element the condition is about.
    pub id: Option<String>,
    /// The element is in the frame (the default with an id).
    #[arg(long, group = "condition")]
    pub exists: bool,
    /// The element is not in the frame.
    #[arg(long, group = "condition")]
    pub absent: bool,
    /// The element has this state flag set, or clear with FLAG=false.
    #[arg(long, group = "condition", value_name = "FLAG[=BOOL]", value_parser = parse_state)]
    pub state: Option<(StateFlag, bool)>,
    /// The element's label or description contains this text.
    #[arg(long, group = "condition")]
    pub text: Option<String>,
    /// The element's value contains this text.
    #[arg(long, group = "condition")]
    pub value: Option<String>,
    /// At least --count nodes match this query, a JSON object as ui.find takes.
    #[arg(long, group = "condition", value_name = "JSON")]
    pub matches: Option<String>,
    #[arg(long, default_value_t = 1, requires = "matches")]
    pub count: usize,
    /// The app state at this path (see state.get) equals --equals.
    #[arg(long, group = "condition", value_name = "PATH", requires = "equals")]
    pub path: Option<String>,
    /// A JSON value; text that is not JSON is taken as a string.
    #[arg(long, requires = "path", allow_hyphen_values = true)]
    pub equals: Option<String>,
    /// Give up after this many milliseconds.
    #[arg(long, default_value_t = 5_000, value_name = "MS")]
    pub timeout: u64,
    /// Check every this many milliseconds.
    #[arg(long, default_value_t = 50, value_name = "MS")]
    pub interval: u64,
}

fn parse_keystroke(source: &str) -> Result<String, String> {
    control::keys::validate(source)?;
    Ok(source.to_string())
}

fn parse_state(source: &str) -> Result<(StateFlag, bool), String> {
    let (flag, value) = match source.split_once('=') {
        Some((flag, value)) => {
            let value = match value.trim() {
                "true" | "1" | "yes" => true,
                "false" | "0" | "no" => false,
                other => return Err(format!("`{other}` is not true or false")),
            };
            (flag, value)
        }
        None => (source, true),
    };
    Ok((flag.parse()?, value))
}

fn parse_argument(source: &str) -> Result<(String, String), String> {
    let (name, value) = source
        .split_once('=')
        .ok_or_else(|| format!("`{source}` is not name=value"))?;
    if name.trim().is_empty() {
        return Err(format!("`{source}` has no name"));
    }
    Ok((name.trim().to_string(), value.to_string()))
}

/// How the result of a call is printed.
#[derive(Clone, Debug, PartialEq)]
pub enum Present {
    /// Readable by default, JSON with --json.
    Result,
    /// The raw JSON result, always.
    Raw,
    /// Decode the PNG and write it to this file.
    Screenshot { out: PathBuf },
}

/// What a command line asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Call {
        method: String,
        params: Value,
        present: Present,
        /// Longer than the global request timeout, for waits.
        deadline_ms: Option<u64>,
    },
    Subscribe {
        params: SubscribeParams,
        count: Option<usize>,
        duration_ms: Option<u64>,
    },
    Launch(LaunchArgs),
}

fn call<M: Method>(params: M::Params) -> Action
where
    M::Params: Serialize,
{
    Action::Call {
        method: M::NAME.to_string(),
        params: serde_json::to_value(params).expect("parameters serialize"),
        present: Present::Result,
        deadline_ms: None,
    }
}

impl Operation {
    /// The request this command line makes. `stdin` reads standard input
    /// for `ui.type --stdin`.
    pub fn action(
        &self,
        global: &Global,
        stdin: impl FnOnce() -> std::io::Result<String>,
    ) -> Result<Action, String> {
        let window = global.window.map(WindowId);
        let modifiers = |list: &Option<Modifiers>| list.unwrap_or_default();
        Ok(match self {
            Self::Launch(args) => Action::Launch(args.clone()),
            Self::Call { method, params } => {
                let params = match params {
                    Some(text) => serde_json::from_str(text)
                        .map_err(|error| format!("the parameters are not JSON: {error}"))?,
                    None => Value::Null,
                };
                Action::Call {
                    method: method.clone(),
                    params,
                    present: Present::Raw,
                    deadline_ms: None,
                }
            }
            Self::AppInfo => call::<m::AppInfo>(Empty {}),
            Self::AppQuit => call::<m::AppQuit>(Empty {}),
            Self::AppQueue => call::<m::AppQueue>(Empty {}),
            Self::ProfilePaths => call::<m::ProfilePaths>(Empty {}),
            Self::WindowList => call::<m::WindowList>(Empty {}),
            Self::WindowFocus => call::<m::WindowFocus>(WindowParams { window }),
            Self::WindowResize { width, height } => call::<m::WindowResize>(ResizeParams {
                window,
                width: *width,
                height: *height,
            }),
            Self::WindowMove { x, y } => call::<m::WindowMove>(MoveParams {
                window,
                x: *x,
                y: *y,
            }),
            Self::WindowMinimize => call::<m::WindowMinimize>(WindowParams { window }),
            Self::WindowMaximize => call::<m::WindowMaximize>(WindowParams { window }),
            Self::WindowClose => call::<m::WindowClose>(WindowParams { window }),
            Self::WindowScheme { scheme } => call::<m::WindowScheme>(SchemeParams {
                window,
                scheme: *scheme,
            }),
            Self::UiTree(query) => call::<m::UiTree>(query.query(window)),
            Self::UiFind(query) => call::<m::UiFind>(query.query(window)),
            Self::UiGet { id } => call::<m::UiGet>(GetParams {
                window,
                id: id.clone(),
            }),
            Self::UiClick {
                target,
                pointer,
                count,
            } => call::<m::UiClick>(ClickParams {
                window,
                target: target.clone(),
                button: pointer.button,
                modifiers: modifiers(&pointer.modifiers),
                count: *count,
            }),
            Self::UiHover {
                target,
                modifiers: held,
            } => call::<m::UiHover>(HoverParams {
                window,
                target: target.clone(),
                modifiers: modifiers(held),
            }),
            Self::UiPress { target, pointer } => call::<m::UiPress>(PressParams {
                window,
                target: target.clone(),
                button: pointer.button,
                modifiers: modifiers(&pointer.modifiers),
            }),
            Self::UiRelease { target, pointer } => call::<m::UiRelease>(ReleaseParams {
                window,
                target: target.clone(),
                button: pointer.button,
                modifiers: modifiers(&pointer.modifiers),
            }),
            Self::UiDrag {
                from,
                to,
                pointer,
                steps,
            } => call::<m::UiDrag>(DragParams {
                window,
                from: from.clone(),
                to: to.clone(),
                button: pointer.button,
                modifiers: modifiers(&pointer.modifiers),
                steps: *steps,
            }),
            Self::UiScroll {
                target,
                dx,
                dy,
                lines,
                modifiers: held,
            } => call::<m::UiScroll>(ScrollParams {
                window,
                target: target.clone(),
                dx: *dx,
                dy: *dy,
                unit: if *lines {
                    ScrollUnit::Lines
                } else {
                    ScrollUnit::Pixels
                },
                modifiers: modifiers(held),
            }),
            Self::UiDrop {
                target,
                paths,
                hover,
                leave,
            } => call::<m::UiDrop>(DropParams {
                window,
                target: target.clone(),
                paths: paths.clone(),
                phase: if *leave {
                    DropPhase::Leave
                } else if *hover {
                    DropPhase::Hover
                } else {
                    DropPhase::Drop
                },
            }),
            Self::UiFocus { id } => call::<m::UiFocus>(FocusParams {
                window,
                id: id.clone(),
            }),
            Self::UiKey { keys } => call::<m::UiKey>(KeyParams {
                window,
                keys: keys.clone(),
            }),
            Self::UiType {
                text,
                stdin: from_stdin,
                into,
            } => {
                let text = match (text, from_stdin) {
                    (_, true) => stdin()
                        .map_err(|error| format!("standard input could not be read: {error}"))?,
                    (Some(text), false) => text.clone(),
                    (None, false) => return Err("give the text, or --stdin".into()),
                };
                if text.is_empty() {
                    return Err("the text to type is empty".into());
                }
                call::<m::UiType>(TypeParams {
                    window,
                    text,
                    id: into.clone(),
                })
            }
            Self::UiWait(wait) => {
                let until = wait.predicate()?;
                let mut action = call::<m::UiWait>(WaitParams {
                    window,
                    until,
                    timeout_ms: wait.timeout,
                    interval_ms: wait.interval,
                });
                if let Action::Call { deadline_ms, .. } = &mut action {
                    // The app answers `timeout` itself; leave it time to.
                    *deadline_ms = Some(global.request_timeout.max(wait.timeout + 5_000));
                }
                action
            }
            Self::UiScreenshot { out, id } => {
                let mut action = call::<m::UiScreenshot>(ScreenshotParams {
                    window,
                    id: id.clone(),
                });
                if let Action::Call { present, .. } = &mut action {
                    *present = Present::Screenshot { out: out.clone() };
                }
                action
            }
            Self::CommandList { enabled } => call::<m::CommandList>(CommandListParams {
                window,
                enabled_only: *enabled,
            }),
            Self::CommandRun { id, args } => call::<m::CommandRun>(CommandRunParams {
                window,
                id: id.clone(),
                args: args
                    .iter()
                    .map(|(name, value)| (name.clone(), Value::String(value.clone())))
                    .collect::<Map<_, _>>(),
            }),
            Self::StateGet { path } => call::<m::StateGet>(StateParams { path: path.clone() }),
            Self::EventsSubscribe {
                topics,
                count,
                duration,
            } => Action::Subscribe {
                params: SubscribeParams {
                    topics: topics.clone(),
                },
                count: *count,
                duration_ms: *duration,
            },
            Self::LogTail { lines, level } => call::<m::LogTail>(LogTailParams {
                lines: *lines,
                level: *level,
            }),
            Self::PerfSample { reset } => call::<m::PerfSample>(PerfParams {
                window,
                reset: *reset,
            }),
        })
    }
}

impl WaitArgs {
    fn predicate(&self) -> Result<Predicate, String> {
        let id = || {
            self.id
                .clone()
                .ok_or_else(|| "this condition needs the element's id".to_string())
        };
        if self.id.is_some() && (self.path.is_some() || self.matches.is_some()) {
            return Err(
                "an element id goes with --exists, --absent, --state, --text or --value".into(),
            );
        }
        if let Some(query) = &self.matches {
            let query: Query = serde_json::from_str(query)
                .map_err(|error| format!("--matches takes a JSON query: {error}"))?;
            return Ok(Predicate::Matches {
                query,
                count: self.count,
            });
        }
        if let (Some(path), Some(equals)) = (&self.path, &self.equals) {
            let equals =
                serde_json::from_str(equals).unwrap_or_else(|_| Value::String(equals.clone()));
            return Ok(Predicate::AppState {
                path: path.clone(),
                equals,
            });
        }
        Ok(if self.absent {
            Predicate::Absent { id: id()? }
        } else if let Some((flag, value)) = self.state {
            Predicate::State {
                id: id()?,
                flag,
                value,
            }
        } else if let Some(text) = &self.text {
            Predicate::Text {
                id: id()?,
                contains: text.clone(),
            }
        } else if let Some(value) = &self.value {
            Predicate::Value {
                id: id()?,
                contains: value.clone(),
            }
        } else {
            Predicate::Exists {
                id: id().map_err(|_| {
                    "give an element id, --matches or --path with --equals".to_string()
                })?,
            }
        })
    }
}
