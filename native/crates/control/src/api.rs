//! The parameters and results of every method.
//!
//! Parameters refuse unknown fields, so a misspelt option fails loudly
//! instead of being ignored. Optional fields have the default their
//! documentation names. A `window` left out means the app's main window.

use crate::wire::{Point, Rect, Role, StateFlag, TreeNode};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

fn is_false(value: &bool) -> bool {
    !*value
}

/// No parameters, or no result: `{}`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Empty {}

/// A window of the app, as GPUI numbers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WindowId(pub u64);

impl fmt::Display for WindowId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

// --- auth -------------------------------------------------------------------

/// `auth`: the first request of every connection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuthParams {
    /// The token of the instance's discovery file.
    pub token: String,
    /// The protocol revision the client speaks.
    pub protocol: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthResult {
    pub protocol: u32,
    pub app_version: String,
    pub pid: u32,
}

// --- app --------------------------------------------------------------------

/// `app.info`: what is running.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInfo {
    /// The product's display name, from `branding/app.json`.
    pub name: String,
    pub version: String,
    pub pid: u32,
    /// `windows`, `macos` or `linux`.
    pub platform: String,
    pub protocol: u32,
    /// The profile directory, when the instance has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<PathBuf>,
}

impl AppInfo {
    /// The info of this process: its id, platform and protocol filled in.
    pub fn current(
        name: impl Into<String>,
        version: impl Into<String>,
        profile: Option<PathBuf>,
    ) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
            pid: std::process::id(),
            platform: std::env::consts::OS.to_string(),
            protocol: crate::protocol::PROTOCOL_VERSION,
            profile,
        }
    }
}

/// `app.queue`: what waits in the message queue of the app's thread.
///
/// Key presses posted to a window (the end-to-end runner's win32 tier) are
/// handled when that thread takes them from its queue, and nothing tells
/// the sender when it has. Once `posted` reads false, every message posted
/// before the call was taken and handled: the call runs on that thread,
/// between two messages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    /// A posted message is still in the queue. Always false on a platform
    /// without posted messages.
    pub posted: bool,
}

/// `profile.paths`: where the instance keeps its files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfilePaths {
    pub root: PathBuf,
    /// The discovery file of the control server.
    pub control: PathBuf,
    /// Every other file by name, such as `log`, `window_state` and `settings`.
    #[serde(default)]
    pub files: BTreeMap<String, PathBuf>,
}

impl ProfilePaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            control: root.join(crate::discovery::DISCOVERY_FILE),
            root,
            files: BTreeMap::new(),
        }
    }

    pub fn file(mut self, name: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        self.files.insert(name.into(), path.into());
        self
    }
}

// --- window -----------------------------------------------------------------

/// Methods that act on one window and take nothing else.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WindowParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scheme {
    #[default]
    Dark,
    Light,
}

impl fmt::Display for Scheme {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Dark => "dark",
            Self::Light => "light",
        })
    }
}

impl FromStr for Scheme {
    type Err = String;

    fn from_str(source: &str) -> Result<Self, String> {
        match source.trim() {
            "dark" => Ok(Self::Dark),
            "light" => Ok(Self::Light),
            other => Err(format!("unknown scheme `{other}`; schemes: dark, light")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowInfo {
    pub id: WindowId,
    pub title: String,
    /// Position and size on the screen, in logical pixels.
    pub bounds: Rect,
    pub scale_factor: f32,
    /// The window has the keyboard.
    pub active: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    pub scheme: Scheme,
}

/// `window.list`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WindowList {
    pub windows: Vec<WindowInfo>,
}

/// `window.resize`: the new size of the content, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResizeParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub width: f32,
    pub height: f32,
}

/// `window.move`: the new top-left corner on the screen, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MoveParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub x: f32,
    pub y: f32,
}

/// `window.scheme`: reads the colour scheme, or sets it when `scheme` is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchemeParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheme: Option<Scheme>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemeResult {
    pub scheme: Scheme,
}

// --- ui: reading --------------------------------------------------------------

/// `ui.tree` and `ui.find`: which nodes to return. Every criterion given
/// must hold; none given matches every node.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    /// Only this node and its descendants.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    /// The node with exactly this id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Nodes whose id starts with this, such as `sidebar.row.`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_prefix: Option<String>,
    /// Nodes of any of these roles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub role: Vec<Role>,
    /// Flags that must be set (`true`) or clear (`false`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub states: BTreeMap<StateFlag, bool>,
    /// Text the label, value or description contains (case-sensitive).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Levels below `root` (or below the top) to include; 0 is the root only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_depth: Option<usize>,
    /// At most this many matching nodes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
}

/// `ui.find`: the matching nodes, in tree order.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub nodes: Vec<TreeNode>,
}

/// `ui.get`: one node by id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GetParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub id: String,
}

// --- ui: pointer and keyboard -------------------------------------------------

/// Where a pointer action lands: an element, by automation id (at its
/// centre), or a window point in logical pixels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Target {
    Id(String),
    Point(Point),
}

impl fmt::Display for Target {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Id(id) => formatter.write_str(id),
            Self::Point(point) => write!(formatter, "@{point}"),
        }
    }
}

impl FromStr for Target {
    type Err = String;

    /// Reads an id, or `@x,y` for a window point.
    fn from_str(source: &str) -> Result<Self, String> {
        let source = source.trim();
        if let Some(point) = source.strip_prefix('@') {
            return point.parse().map(Self::Point);
        }
        if source.is_empty() {
            return Err("an element id or @x,y is needed".into());
        }
        Ok(Self::Id(source.to_string()))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MouseButton {
    #[default]
    Left,
    Right,
    Middle,
    /// The fourth button, which goes back (`XBUTTON1` on Windows).
    Back,
    /// The fifth button, which goes forward (`XBUTTON2` on Windows).
    Forward,
}

impl FromStr for MouseButton {
    type Err = String;

    fn from_str(source: &str) -> Result<Self, String> {
        match source.trim() {
            "left" => Ok(Self::Left),
            "right" => Ok(Self::Right),
            "middle" => Ok(Self::Middle),
            "back" => Ok(Self::Back),
            "forward" => Ok(Self::Forward),
            other => Err(format!(
                "unknown button `{other}`; buttons: left, right, middle, back, forward"
            )),
        }
    }
}

fn is_left(button: &MouseButton) -> bool {
    *button == MouseButton::Left
}

/// Keys held during a pointer action. `platform` is Cmd on macOS and the
/// Windows key elsewhere, as in GPUI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Modifiers {
    #[serde(skip_serializing_if = "is_false")]
    pub control: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub alt: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub shift: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub platform: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub function: bool,
}

impl Modifiers {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl FromStr for Modifiers {
    type Err = String;

    /// Reads a comma or `-` separated list, such as `ctrl,shift`.
    fn from_str(source: &str) -> Result<Self, String> {
        let mut modifiers = Self::default();
        for name in source
            .split([',', '-', '+'])
            .map(str::trim)
            .filter(|name| !name.is_empty())
        {
            let flag = match name.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => &mut modifiers.control,
                "alt" | "option" => &mut modifiers.alt,
                "shift" => &mut modifiers.shift,
                "cmd" | "super" | "win" | "platform" => &mut modifiers.platform,
                "fn" | "function" => &mut modifiers.function,
                _ => {
                    return Err(format!(
                        "unknown modifier `{name}`; modifiers: ctrl, alt, shift, cmd, fn"
                    ));
                }
            };
            *flag = true;
        }
        Ok(modifiers)
    }
}

fn one() -> u32 {
    1
}

fn is_one(value: &u32) -> bool {
    *value == 1
}

/// `ui.click`: press and release, `count` times in a row (2 is a double click).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClickParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub target: Target,
    #[serde(default, skip_serializing_if = "is_left")]
    pub button: MouseButton,
    #[serde(default, skip_serializing_if = "Modifiers::is_empty")]
    pub modifiers: Modifiers,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub count: u32,
}

/// `ui.hover`: move the pointer there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HoverParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub target: Target,
    #[serde(default, skip_serializing_if = "Modifiers::is_empty")]
    pub modifiers: Modifiers,
}

/// `ui.press`: move there and press a button without releasing it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub target: Target,
    #[serde(default, skip_serializing_if = "is_left")]
    pub button: MouseButton,
    #[serde(default, skip_serializing_if = "Modifiers::is_empty")]
    pub modifiers: Modifiers,
}

/// `ui.release`: release a pressed button, where the pointer is or after
/// moving to `target`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    #[serde(default, skip_serializing_if = "is_left")]
    pub button: MouseButton,
    #[serde(default, skip_serializing_if = "Modifiers::is_empty")]
    pub modifiers: Modifiers,
}

fn default_steps() -> u32 {
    10
}

/// `ui.drag`: press at `from`, move in `steps` moves to `to`, release.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DragParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub from: Target,
    pub to: Target,
    #[serde(default, skip_serializing_if = "is_left")]
    pub button: MouseButton,
    #[serde(default, skip_serializing_if = "Modifiers::is_empty")]
    pub modifiers: Modifiers,
    #[serde(default = "default_steps")]
    pub steps: u32,
}

/// What `ui.drop` does with the files it drags in from the file manager.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DropPhase {
    /// They enter the window over the target and drop there.
    #[default]
    Drop,
    /// They enter the window over the target, or move to it, and stay.
    Hover,
    /// The files dragged over the window leave it without a drop; the
    /// target is not read.
    Leave,
}

fn is_drop(phase: &DropPhase) -> bool {
    *phase == DropPhase::Drop
}

/// `ui.drop`: files dragged from the system's file manager over a target,
/// as the platform reports such a drag to the window, then dropped there
/// (F-081). Nothing leaves the app: no drag starts on the desktop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub target: Target,
    /// The files dragged, as absolute paths.
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default, skip_serializing_if = "is_drop")]
    pub phase: DropPhase,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScrollUnit {
    #[default]
    Pixels,
    Lines,
}

fn is_pixels(unit: &ScrollUnit) -> bool {
    *unit == ScrollUnit::Pixels
}

/// `ui.scroll`: a wheel event over the target. Positive `dy` scrolls the
/// content up, as a wheel turned toward the person does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScrollParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub target: Target,
    #[serde(default)]
    pub dx: f32,
    #[serde(default)]
    pub dy: f32,
    #[serde(default, skip_serializing_if = "is_pixels")]
    pub unit: ScrollUnit,
    #[serde(default, skip_serializing_if = "Modifiers::is_empty")]
    pub modifiers: Modifiers,
}

/// Where a pointer action landed, and the element under it then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pointed {
    pub x: f32,
    pub y: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

/// `ui.drag`'s result.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dragged {
    pub from: Pointed,
    pub to: Pointed,
}

/// `ui.focus`: give the keyboard to an element.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FocusParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub id: String,
}

/// `ui.key`: keystrokes in GPUI's syntax, dispatched in order to the
/// focused element, such as `["ctrl-k", "escape"]`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub keys: Vec<String>,
}

/// `ui.type`: text through the focused element's input handler, the path
/// of the keyboard and IME. With `id`, that element is focused first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

// --- ui: waiting and capture ----------------------------------------------------

fn default_true() -> bool {
    true
}

fn default_count() -> usize {
    1
}

/// A condition `ui.wait` waits for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Predicate {
    /// The node is in the frame.
    Exists { id: String },
    /// The node is not in the frame.
    Absent { id: String },
    /// The node is in the frame with this flag set (or clear, with `value: false`).
    State {
        id: String,
        flag: StateFlag,
        #[serde(default = "default_true")]
        value: bool,
    },
    /// The node's label or description contains this text.
    Text { id: String, contains: String },
    /// The node's value contains this text.
    Value { id: String, contains: String },
    /// At least `count` nodes match the query.
    Matches {
        query: Query,
        #[serde(default = "default_count")]
        count: usize,
    },
    /// The app state at this path equals this JSON value (see `state.get`).
    AppState { path: String, equals: Value },
}

fn default_timeout_ms() -> u64 {
    5_000
}

fn default_interval_ms() -> u64 {
    50
}

/// `ui.wait`: check `until` every `interval_ms` until it holds, or fail with
/// `timeout` after `timeout_ms`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub until: Predicate,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
    #[serde(default = "default_interval_ms")]
    pub interval_ms: u64,
}

impl WaitParams {
    pub fn new(until: Predicate) -> Self {
        Self {
            window: None,
            until,
            timeout_ms: default_timeout_ms(),
            interval_ms: default_interval_ms(),
        }
    }
}

/// What a wait observed when its condition held.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WaitResult {
    pub elapsed_ms: u64,
    /// The node the condition was about, when it exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<TreeNode>,
    /// The app state value, for `app_state`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<Value>,
    /// How many nodes matched, for `matches`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
}

/// `ui.screenshot`: the window's content, or one element cropped.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenshotParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

/// A PNG image, base64 on the wire.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Screenshot {
    /// Size in device pixels.
    pub width: u32,
    pub height: u32,
    pub scale_factor: f32,
    #[serde(rename = "data", with = "base64_bytes")]
    pub png: Vec<u8>,
}

impl fmt::Debug for Screenshot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Screenshot")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("scale_factor", &self.scale_factor)
            .field("png", &format_args!("{} bytes", self.png.len()))
            .finish()
    }
}

mod base64_bytes {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        STANDARD.decode(text).map_err(serde::de::Error::custom)
    }
}

// --- commands -------------------------------------------------------------------

/// `command.list`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandListParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    /// Only the commands that can run now with their default arguments.
    #[serde(default, skip_serializing_if = "is_false")]
    pub enabled_only: bool,
}

/// One argument of a command, as the command table describes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandParam {
    pub name: String,
    /// `pane`, `session`, `tab`, `directory` or `text`.
    pub kind: String,
    pub required: bool,
    pub about: String,
}

/// One command of the table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandInfo {
    /// The dotted id, such as `chat.new`.
    pub id: String,
    pub title: String,
    /// Its chords on this platform, in GPUI's keystroke syntax.
    #[serde(default)]
    pub keys: Vec<String>,
    /// The first chord as a person reads it, such as `Ctrl+N`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Where its chords apply: `window`, `search` or `composer`.
    pub scope: String,
    #[serde(default)]
    pub params: Vec<CommandParam>,
    /// Where it is offered: `menu`, `palette`, `tooltip`.
    #[serde(default)]
    pub surfaces: Vec<String>,
    /// Whether it can run now with its default arguments.
    pub enabled: bool,
    /// Why it cannot, when it cannot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandList {
    pub commands: Vec<CommandInfo>,
}

/// `command.run`: a command of the table with its arguments, each a
/// string or a number, as `Invocation::parse` in the app reads them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandRunParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    pub id: String,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub args: Map<String, Value>,
}

// --- state, events, logs, performance -----------------------------------------------

/// `state.get`: the app state (sessions, panes, drafts, connection,
/// settings, inbox, notices), or the part at `path`. The result is the JSON
/// value itself.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateParams {
    /// A dotted path with numeric indices (`panes.0.chat.session`), or a
    /// JSON pointer (`/panes/0/chat/session`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// What a subscription can follow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Topic {
    /// A frame changed a window's automation tree.
    Tree,
    /// A notice was shown.
    Notice,
    /// An event from the agent server.
    Agent,
    /// A command of the table ran, or was refused.
    Command,
    /// A log record.
    Log,
}

impl Topic {
    pub const ALL: [Topic; 5] = [
        Self::Tree,
        Self::Notice,
        Self::Agent,
        Self::Command,
        Self::Log,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Tree => "tree",
            Self::Notice => "notice",
            Self::Agent => "agent",
            Self::Command => "command",
            Self::Log => "log",
        }
    }
}

impl FromStr for Topic {
    type Err = String;

    fn from_str(source: &str) -> Result<Self, String> {
        let wanted = source.trim().trim_end_matches('s');
        Self::ALL
            .into_iter()
            .find(|topic| topic.name() == wanted)
            .ok_or_else(|| {
                format!("unknown topic `{source}`; topics: tree, notice, agent, command, log")
            })
    }
}

/// `events.subscribe`: no topic means every topic.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubscribeParams {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub topics: Vec<Topic>,
}

impl SubscribeParams {
    pub fn wants(&self, topic: Topic) -> bool {
        self.topics.is_empty() || self.topics.contains(&topic)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subscribed {
    pub subscription: u64,
}

/// `events.unsubscribe`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnsubscribeParams {
    pub subscription: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoticeLevel {
    #[default]
    Info,
    Warning,
    Error,
}

/// One event of a subscription.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "topic", rename_all = "lowercase")]
pub enum Event {
    Tree {
        window: WindowId,
    },
    Notice {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
        level: NoticeLevel,
        text: String,
    },
    Agent {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<String>,
        /// The agent server's event type, such as `session.status`.
        kind: String,
        #[serde(default, skip_serializing_if = "Value::is_null")]
        data: Value,
    },
    /// A command of the table, from a click, a chord or `command.run`.
    Command {
        /// The command's id, such as `chat.open`.
        id: String,
        /// Its arguments as `command.run` takes them.
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        args: Map<String, Value>,
        /// Why it did not run, when its rule refused it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        refused: Option<String>,
    },
    Log(LogLine),
}

impl Event {
    pub fn topic(&self) -> Topic {
        match self {
            Self::Tree { .. } => Topic::Tree,
            Self::Notice { .. } => Topic::Notice,
            Self::Agent { .. } => Topic::Agent,
            Self::Command { .. } => Topic::Command,
            Self::Log(_) => Topic::Log,
        }
    }
}

/// Severity of a log record, most severe first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl LogLevel {
    pub fn name(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }

    /// Whether a record of this level passes a `minimum` filter.
    pub fn at_least(self, minimum: LogLevel) -> bool {
        self <= minimum
    }
}

impl FromStr for LogLevel {
    type Err = String;

    fn from_str(source: &str) -> Result<Self, String> {
        match source.trim().to_ascii_lowercase().as_str() {
            "error" => Ok(Self::Error),
            "warn" | "warning" => Ok(Self::Warn),
            "info" => Ok(Self::Info),
            "debug" => Ok(Self::Debug),
            "trace" => Ok(Self::Trace),
            other => Err(format!(
                "unknown level `{other}`; levels: error, warn, info, debug, trace"
            )),
        }
    }
}

/// One record of the app log.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogLine {
    /// UTC, such as `2026-12-10T02:30:00.123Z`.
    pub time: String,
    pub level: LogLevel,
    pub target: String,
    pub message: String,
}

impl LogLine {
    /// Reads the app log's format, `<time> <LEVEL> <target>: <message>`
    /// (`desktop/src/logging.rs`). Lines that do not start a record, such as
    /// a backtrace, continue the previous record's message.
    pub fn parse_log(text: &str) -> Vec<LogLine> {
        let mut lines: Vec<LogLine> = Vec::new();
        for raw in text.lines() {
            match Self::parse_record(raw) {
                Some(line) => lines.push(line),
                None => {
                    if let Some(last) = lines.last_mut() {
                        last.message.push('\n');
                        last.message.push_str(raw);
                    }
                }
            }
        }
        lines
    }

    fn parse_record(raw: &str) -> Option<LogLine> {
        let (time, rest) = raw.split_once(' ')?;
        if !(time.len() >= 20 && time.ends_with('Z') && time.as_bytes()[4] == b'-') {
            return None;
        }
        let rest = rest.trim_start();
        let (level, rest) = rest.split_once(' ')?;
        let level: LogLevel = level.parse().ok()?;
        let (target, message) = rest.trim_start().split_once(": ")?;
        if target.is_empty() || target.contains(' ') {
            return None;
        }
        Some(LogLine {
            time: time.to_string(),
            level,
            target: target.to_string(),
            message: message.to_string(),
        })
    }
}

fn default_lines() -> usize {
    100
}

/// `log.tail`: the last records, oldest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogTailParams {
    #[serde(default = "default_lines")]
    pub lines: usize,
    /// Only records at least this severe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<LogLevel>,
}

impl Default for LogTailParams {
    fn default() -> Self {
        Self {
            lines: default_lines(),
            level: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogTail {
    pub lines: Vec<LogLine>,
}

/// `perf.sample`: measurements since launch, or since the last `reset`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerfParams {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowId>,
    /// Start a new measurement period after this sample.
    #[serde(default, skip_serializing_if = "is_false")]
    pub reset: bool,
}

/// Frame times over the measurement period, in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FrameStats {
    pub count: u64,
    pub mean_ms: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
}

impl FrameStats {
    /// Statistics of a set of frame durations, by nearest rank.
    pub fn from_durations(durations_ms: &[f64]) -> Self {
        if durations_ms.is_empty() {
            return Self::default();
        }
        let mut sorted = durations_ms.to_vec();
        sorted.sort_by(f64::total_cmp);
        let rank = |percent: f64| {
            let index = ((percent / 100.) * sorted.len() as f64).ceil() as usize;
            sorted[index.clamp(1, sorted.len()) - 1]
        };
        Self {
            count: sorted.len() as u64,
            mean_ms: sorted.iter().sum::<f64>() / sorted.len() as f64,
            p50_ms: rank(50.),
            p95_ms: rank(95.),
            p99_ms: rank(99.),
            max_ms: sorted[sorted.len() - 1],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    /// Physical memory in use (working set, resident set).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resident_bytes: Option<u64>,
    /// Memory committed to the process alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub private_bytes: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PerfSample {
    pub uptime_ms: u64,
    /// Length of the measurement period.
    pub period_ms: u64,
    pub frames: FrameStats,
    pub memory: Memory,
    /// Sizes of the lists the budgets watch, such as `sidebar.rows`.
    #[serde(default)]
    pub lists: BTreeMap<String, u64>,
}
