//! The method table: one marker type per method, binding its wire name to
//! its parameter and result types, for typed calls
//! (`client.call::<methods::UiClick>(params)`) and for the server's dispatch.

use crate::api;
use crate::wire;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// A method of the protocol.
pub trait Method {
    const NAME: &'static str;
    type Params: Serialize + DeserializeOwned + Send + 'static;
    type Result: Serialize + DeserializeOwned + Send + 'static;
}

/// Who answers a method.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Served {
    /// The control server itself, from the connection or from other methods.
    Server,
    /// The app, through its [`crate::Handler`].
    App,
}

/// One row of the method table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MethodSpec {
    pub name: &'static str,
    pub served: Served,
    pub summary: &'static str,
}

macro_rules! methods {
    ($(
        $(#[$doc:meta])*
        $marker:ident = $name:literal, $served:ident, ($params:ty) -> $result:ty, $summary:literal;
    )*) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Copy, Debug)]
            pub enum $marker {}

            impl Method for $marker {
                const NAME: &'static str = $name;
                type Params = $params;
                type Result = $result;
            }
        )*

        /// Every method, in documentation order.
        pub const ALL: &[MethodSpec] = &[$(MethodSpec {
            name: $name,
            served: Served::$served,
            summary: $summary,
        }),*];
    };
}

methods! {
    Auth = "auth", Server, (api::AuthParams) -> api::AuthResult,
        "Authenticate the connection with the instance's token; always first.";
    AppInfo = "app.info", App, (api::Empty) -> api::AppInfo,
        "Name, version, process id, platform and profile of the instance.";
    AppQuit = "app.quit", App, (api::Empty) -> api::Empty,
        "Quit the app.";
    AppQueue = "app.queue", App, (api::Empty) -> api::Queue,
        "Whether the app's thread still holds posted messages, such as posted keys.";
    ProfilePaths = "profile.paths", App, (api::Empty) -> api::ProfilePaths,
        "The profile directory and the files the app keeps in it.";
    WindowList = "window.list", App, (api::Empty) -> api::WindowList,
        "Every window with its bounds, state and scheme.";
    WindowFocus = "window.focus", App, (api::WindowParams) -> api::Empty,
        "Bring a window to the front and give it the keyboard.";
    WindowResize = "window.resize", App, (api::ResizeParams) -> api::WindowInfo,
        "Resize a window's content.";
    WindowMove = "window.move", App, (api::MoveParams) -> api::WindowInfo,
        "Move a window on the screen.";
    WindowMinimize = "window.minimize", App, (api::WindowParams) -> api::Empty,
        "Minimize a window.";
    WindowMaximize = "window.maximize", App, (api::WindowParams) -> api::Empty,
        "Maximize a window, or restore a maximized one.";
    WindowClose = "window.close", App, (api::WindowParams) -> api::Empty,
        "Close a window.";
    WindowScheme = "window.scheme", App, (api::SchemeParams) -> api::SchemeResult,
        "Read or set the colour scheme.";
    UiTree = "ui.tree", Server, (api::Query) -> wire::Tree,
        "The automation tree of the last frame, whole or filtered (ancestors kept).";
    UiFind = "ui.find", Server, (api::Query) -> api::Found,
        "The nodes that match a query, in tree order.";
    UiGet = "ui.get", Server, (api::GetParams) -> wire::TreeNode,
        "One node by id.";
    UiClick = "ui.click", App, (api::ClickParams) -> api::Pointed,
        "Click an element or a window point.";
    UiHover = "ui.hover", App, (api::HoverParams) -> api::Pointed,
        "Move the pointer over an element or a window point.";
    UiPress = "ui.press", App, (api::PressParams) -> api::Pointed,
        "Press a mouse button without releasing it.";
    UiRelease = "ui.release", App, (api::ReleaseParams) -> api::Pointed,
        "Release a pressed mouse button.";
    UiDrag = "ui.drag", App, (api::DragParams) -> api::Dragged,
        "Drag from one target to another.";
    UiScroll = "ui.scroll", App, (api::ScrollParams) -> api::Pointed,
        "Turn the wheel over a target.";
    UiDrop = "ui.drop", App, (api::DropParams) -> api::Pointed,
        "Drag files from the file manager over a target and drop them there.";
    UiFocus = "ui.focus", App, (api::FocusParams) -> api::Empty,
        "Give the keyboard to an element.";
    UiKey = "ui.key", App, (api::KeyParams) -> api::Empty,
        "Press keystrokes such as ctrl-k, escape, shift-tab.";
    UiType = "ui.type", App, (api::TypeParams) -> api::Empty,
        "Enter text through the focused element's input handler.";
    UiWait = "ui.wait", Server, (api::WaitParams) -> api::WaitResult,
        "Wait until a condition on the tree or the app state holds.";
    UiScreenshot = "ui.screenshot", App, (api::ScreenshotParams) -> api::Screenshot,
        "Capture a window, or one element, as PNG.";
    CommandList = "command.list", App, (api::CommandListParams) -> api::CommandList,
        "The command table with each command's state.";
    CommandRun = "command.run", App, (api::CommandRunParams) -> api::Empty,
        "Run a command of the table with its arguments.";
    StateGet = "state.get", Server, (api::StateParams) -> serde_json::Value,
        "The app state, or the part at a path.";
    EventsSubscribe = "events.subscribe", Server, (api::SubscribeParams) -> api::Subscribed,
        "Stream tree, notice, agent, command and log events on this connection.";
    EventsUnsubscribe = "events.unsubscribe", Server, (api::UnsubscribeParams) -> api::Empty,
        "Stop a subscription.";
    LogTail = "log.tail", App, (api::LogTailParams) -> api::LogTail,
        "The last records of the app log.";
    PerfSample = "perf.sample", App, (api::PerfParams) -> api::PerfSample,
        "Frame times, memory and list sizes.";
}

/// The row of a method by name.
pub fn find(name: &str) -> Option<&'static MethodSpec> {
    ALL.iter().find(|spec| spec.name == name)
}

#[cfg(test)]
mod tests {
    use super::ALL;
    use std::collections::HashSet;

    #[test]
    fn names_are_unique_dotted_and_cover_the_specification() {
        let names: HashSet<_> = ALL.iter().map(|spec| spec.name).collect();
        assert_eq!(names.len(), ALL.len());
        // doc-007, "Methods".
        for name in [
            "app.info",
            "app.quit",
            "profile.paths",
            "window.list",
            "window.focus",
            "window.resize",
            "window.move",
            "window.minimize",
            "window.maximize",
            "window.close",
            "window.scheme",
            "ui.tree",
            "ui.find",
            "ui.get",
            "ui.click",
            "ui.hover",
            "ui.press",
            "ui.release",
            "ui.drag",
            "ui.scroll",
            "ui.focus",
            "ui.key",
            "ui.type",
            "ui.wait",
            "ui.screenshot",
            "command.list",
            "command.run",
            "state.get",
            "events.subscribe",
            "log.tail",
            "perf.sample",
        ] {
            assert!(names.contains(name), "`{name}` is missing");
        }
        for spec in ALL {
            assert!(spec.name == "auth" || spec.name.contains('.'), "{spec:?}");
            assert!(!spec.summary.is_empty(), "{spec:?}");
        }
    }
}
