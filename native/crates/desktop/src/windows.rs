//! Every window of the application, opened by kind (SH-32).
//!
//! One call, [`open`], opens a window of a [`Kind`], for one item when the
//! kind shows one (in Hideout, a chat or a terminal). The window already
//! showing the same item comes forward instead of a second one being made,
//! where the original
//! leaves that to its framework (SH-29). Each kind reopens at its own
//! remembered frame (`state::frame`) and opens with its own title: the main
//! window's is the product's display name, from `branding/app.json`. Every
//! window is registered here, which is where the control surface finds them
//! (`remote::windows`).
//!
//! The shell opens the main window alone. Hideout's chat window (F-072)
//! is deferred with the chats; a probe kind that only the tests compile
//! proves the opener for any kind.
//!
//! # Opening
//!
//! The toolkit opens a window on a later turn of the interface thread. A
//! request for an item whose window is still opening waits for that window,
//! so a double click never opens two.
//!
//! # Coming forward
//!
//! A window brought forward is activated, as a person's request expects, and
//! its content's keyboard root takes the keyboard when nothing in it had it.
//! An instance launched in the background never activates a window: on
//! Windows the framework's activation simulates an Alt keypress (see
//! `remote`), which would reach the application the person is using.

#[cfg(test)]
mod tests;

use crate::shell::Shell;
use crate::state::frame::{self, Framing};
use futures::channel::oneshot;
use gpui_kit::component::TitleBar;
use gpui_kit::{
    AnyElement, AnyView, AnyWeakView, AnyWindowHandle, App, AppContext as _, Context, Entity,
    FocusHandle, Focusable, Global, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Task, WeakEntity, Window, WindowBackgroundAppearance, WindowOptions, div,
};
use std::collections::HashMap;
use std::rc::Rc;

/// What a window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// The application window: the sidebar and the open section.
    Main,
    /// A window only the tests open, standing in for the kinds to come.
    #[cfg(test)]
    Probe,
}

impl Kind {
    /// Its name in the control surface's state.
    pub fn name(self) -> &'static str {
        match self {
            Self::Main => "main",
            #[cfg(test)]
            Self::Probe => "probe",
        }
    }

    /// The title its windows open with; a window may take another
    /// ([`retitle`]).
    pub fn title(self) -> SharedString {
        match self {
            Self::Main => crate::branding::display_name().into(),
            #[cfg(test)]
            Self::Probe => tests::PROBE_TITLE.into(),
        }
    }

    /// Where its frames are kept, and the sizes it opens at.
    fn framing(self) -> &'static Framing {
        match self {
            Self::Main => &frame::MAIN,
            #[cfg(test)]
            Self::Probe => &tests::PROBE_FRAMING,
        }
    }

    /// Whether its content marks its own frames for the control surface, as
    /// the shell does. The others are hosted in a root that marks them.
    fn measures_itself(self) -> bool {
        matches!(self, Self::Main)
    }
}

/// A window to open: its kind, and the item it shows when the kind shows one.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Target {
    pub kind: Kind,
    pub item: Option<SharedString>,
}

impl Target {
    /// The application window, of which there is one.
    pub fn main() -> Self {
        Self {
            kind: Kind::Main,
            item: None,
        }
    }

    /// The window of `kind` that shows `item`.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "the kinds that show an item, such as Hideout's chat window, come later; the tests' probe kind uses it"
        )
    )]
    pub fn item(kind: Kind, item: impl Into<SharedString>) -> Self {
        Self {
            kind,
            item: Some(item.into()),
        }
    }
}

/// Whether a window brought forward may be activated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Presence {
    /// A person's instance: activation follows their request.
    #[default]
    Foreground,
    /// An instance launched in the background, for tests: it never
    /// activates a window.
    Background,
}

/// What a request to open a window resolves to.
pub type Opened = Result<AnyWindowHandle, SharedString>;

/// Reads a window's keyboard root from its content, while it lives.
type RootFocus = Rc<dyn Fn(&App) -> Option<FocusHandle>>;

/// A window open now.
struct Entry {
    handle: AnyWindowHandle,
    target: Target,
    /// The title it was given, which a headless window cannot report.
    title: SharedString,
    content: AnyWeakView,
    /// Its content's keyboard root.
    root: RootFocus,
}

/// The windows open now, and the requests that wait for one to open.
#[derive(Default)]
struct Registry {
    presence: Presence,
    windows: Vec<Entry>,
    opening: HashMap<Target, Vec<oneshot::Sender<Opened>>>,
}

impl Global for Registry {}

/// The registry, made the first time along with what forgets a window once
/// it is closed, however it was closed.
fn registry(cx: &mut App) -> &mut Registry {
    if !cx.has_global::<Registry>() {
        cx.set_global(Registry::default());
        cx.on_window_closed(|cx, closed| {
            if cx.has_global::<Registry>() {
                cx.global_mut::<Registry>()
                    .windows
                    .retain(|entry| entry.handle.window_id() != closed);
            }
        })
        .detach();
    }
    cx.global_mut::<Registry>()
}

fn entry(window: AnyWindowHandle, cx: &App) -> Option<&Entry> {
    cx.try_global::<Registry>()?
        .windows
        .iter()
        .find(|entry| entry.handle == window)
}

/// Prepares the opener; `background` for an instance launched in the
/// background, whose windows never activate.
pub fn init(background: bool, cx: &mut App) {
    registry(cx).presence = if background {
        Presence::Background
    } else {
        Presence::Foreground
    };
    // Tests run while a person uses the machine: a background instance keeps
    // its windows behind every other window (task-314), unless
    // `LEVELSMITH_TEST_WINDOWS=front` asks to watch them.
    let front = std::env::var(FRONT_VARIABLE).is_ok_and(|value| value.trim() == "front");
    crate::remote::native::keep_behind(background && !front);
}

/// Set to `front` to keep a background instance's windows where the system
/// puts them, on top, to watch a test run.
pub const FRONT_VARIABLE: &str = "LEVELSMITH_TEST_WINDOWS";

/// Opens the window `target` names, or brings forward the one that shows it
/// already. Resolves to the window once it exists; a failure is logged.
pub fn open<V: Render + Focusable>(
    target: Target,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) -> Task<Opened> {
    if let Some(window) = find(&target, cx) {
        bring_forward(window, cx);
        return Task::ready(Ok(window));
    }
    let (answer, answered) = oneshot::channel();
    let first = {
        let waiting = registry(cx).opening.entry(target.clone()).or_default();
        waiting.push(answer);
        waiting.len() == 1
    };
    if first {
        start(target, cx, build);
    }
    cx.spawn(async move |_| {
        answered
            .await
            .unwrap_or_else(|_| Err("the application is closing".into()))
    })
}

/// Asks the toolkit for the window, and answers every request waiting for
/// it once it is there.
fn start<V: Render + Focusable>(
    target: Target,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) {
    let kind = target.kind;
    let framing = kind.framing();
    // Read before the first paint: the window opens where it was.
    let placement = frame::placement(framing, cx);
    let background = registry(cx).presence == Presence::Background;
    let options = WindowOptions {
        window_bounds: Some(placement.window_bounds(background)),
        display_id: placement.display,
        window_background: WindowBackgroundAppearance::Blurred,
        window_min_size: Some(framing.min_size),
        // In the background, shown but not activated: on Windows the
        // platform layer then shows it with `SW_SHOWNOACTIVATE` and never
        // calls `activate`.
        focus: !background,
        show: true,
        ..TitleBar::window_options()
    };
    let shown = target.clone();
    let opened = gpui_kit::open_window(options, cx, move |window, cx| {
        let content = build(window, cx);
        content.update(cx, |_, cx| frame::follow(framing, window, cx));
        track(window.window_handle(), shown, content.downgrade(), cx);
        if crate::remote::native::behind()
            && let Some(hwnd) = crate::remote::native::hwnd(window)
        {
            // Shown without activation, the system put it just under the
            // window in use; it goes behind every window at once. From
            // another thread: the call makes the window handle messages,
            // which must not re-enter this update.
            std::thread::spawn(move || {
                if let Err(error) = crate::remote::native::sink(hwnd) {
                    log::warn!("the window could not go behind the others: {error}");
                }
            });
        }
        retitle(window, kind.title(), cx);
        cx.new(|_| Host {
            content: content.into(),
            measures: !kind.measures_itself(),
        })
    });
    cx.spawn(async move |cx| {
        let opened = opened
            .await
            .map(|(window, _)| window)
            .map_err(|error| SharedString::from(format!("{error:#}")));
        cx.update(|cx| {
            if let Err(error) = &opened {
                log::error!("the {} window did not open: {error}", target.kind.name());
            }
            let waiting = registry(cx).opening.remove(&target).unwrap_or_default();
            for answer in waiting {
                let _ = answer.send(opened.clone());
            }
        });
    })
    .detach();
}

/// Activates `window`, unless the instance runs in the background, and
/// gives the keyboard to its content's root when nothing in it has it.
fn bring_forward(window: AnyWindowHandle, cx: &mut App) {
    let activate = registry(cx).presence == Presence::Foreground;
    let root = root_focus(window, cx);
    let _ = window.update(cx, |_, window, cx| {
        if activate {
            window.activate_window();
        }
        if window.focused(cx).is_none()
            && let Some(root) = root
        {
            window.focus(&root, cx);
        }
    });
}

/// Registers `window` as showing `content`, for `target`. A window that is
/// registered already keeps its title and takes the new target and content.
pub fn track<V: Render + Focusable>(
    window: AnyWindowHandle,
    target: Target,
    content: WeakEntity<V>,
    cx: &mut App,
) {
    let root: RootFocus = {
        let content = content.clone();
        Rc::new(move |cx| {
            content
                .upgrade()
                .map(|content| content.read(cx).focus_handle(cx))
        })
    };
    let content = AnyWeakView::from(content);
    let registry = registry(cx);
    match registry
        .windows
        .iter_mut()
        .find(|entry| entry.handle == window)
    {
        Some(entry) => {
            entry.target = target;
            entry.content = content;
            entry.root = root;
        }
        None => registry.windows.push(Entry {
            handle: window,
            title: target.kind.title(),
            target,
            content,
            root,
        }),
    }
}

/// Names `window`: what the taskbar and the control surface show.
pub fn retitle(window: &mut Window, title: impl Into<SharedString>, cx: &mut App) {
    let title = title.into();
    window.set_window_title(&title);
    let handle = window.window_handle();
    if let Some(entry) = registry(cx)
        .windows
        .iter_mut()
        .find(|entry| entry.handle == handle)
    {
        entry.title = title;
    }
}

/// Closes the window showing `target`; whether one was open.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the kinds that show an item, such as Hideout's chat window, come later; the tests' probe kind uses it"
    )
)]
pub fn close(target: &Target, cx: &mut App) -> bool {
    let Some(window) = find(target, cx) else {
        return false;
    };
    window
        .update(cx, |_, window, _| window.remove_window())
        .is_ok()
}

/// The windows open now: the main window first, then the others in the
/// order they opened.
pub fn all(cx: &App) -> Vec<AnyWindowHandle> {
    let Some(registry) = cx.try_global::<Registry>() else {
        return Vec::new();
    };
    let live = cx.windows();
    let mut open: Vec<&Entry> = registry
        .windows
        .iter()
        .filter(|entry| live.contains(&entry.handle) && entry.content.upgrade().is_some())
        .collect();
    open.sort_by_key(|entry| entry.target.kind != Kind::Main);
    open.into_iter().map(|entry| entry.handle).collect()
}

/// The open window that shows `target`.
pub fn find(target: &Target, cx: &App) -> Option<AnyWindowHandle> {
    all(cx)
        .into_iter()
        .find(|window| entry(*window, cx).is_some_and(|entry| entry.target == *target))
}

/// What a window shows.
pub fn target(window: AnyWindowHandle, cx: &App) -> Option<Target> {
    entry(window, cx).map(|entry| entry.target.clone())
}

/// The title a window was given.
pub fn title(window: AnyWindowHandle, cx: &App) -> Option<SharedString> {
    entry(window, cx).map(|entry| entry.title.clone())
}

/// The view a window shows, such as the shell.
pub fn content(window: AnyWindowHandle, cx: &App) -> Option<AnyView> {
    entry(window, cx)?.content.upgrade()
}

/// The keyboard root of the view a window shows.
pub fn root_focus(window: AnyWindowHandle, cx: &App) -> Option<FocusHandle> {
    let root = entry(window, cx)?.root.clone();
    root(cx)
}

/// The shell's keyboard root takes the keyboard when its window comes
/// forward with nothing focused, as it does when the window opens.
impl Focusable for Shell {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.root_focus()
    }
}

/// The root of a window. For a content that does not mark its own frames,
/// it marks them, so the control surface measures the window and answers
/// its inputs once they are painted (`remote::settle`).
struct Host {
    content: AnyView,
    measures: bool,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content: AnyElement = self.content.clone().into_any_element();
        if !self.measures {
            return content;
        }
        crate::remote::perf::frame_started(window, cx);
        div()
            .size_full()
            .child(content)
            .child(crate::remote::perf::frame_probe())
            .into_any_element()
    }
}
