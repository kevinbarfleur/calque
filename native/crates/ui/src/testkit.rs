//! A headless harness for view tests, enabled by the `test-support` feature.
//!
//! A test mounts a view in a window of the toolkit's test platform, finds its
//! controls in the [automation tree](crate::automation) by id, and drives them
//! with the input a person produces: pointer events at the centre of a node,
//! keystrokes through the window's own dispatch. Nothing reaches into a view,
//! so a test that passes here took the path a real click takes.
//!
//! ```ignore
//! #[gpui_kit::test]
//! fn saving_closes_the_form(cx: &mut TestAppContext) {
//!     let mut ui = Harness::mount(cx, Options::default(), |_, cx| cx.new(|_| Form::default()));
//!     ui.type_text("Notes");
//!     ui.click("form.save");
//!     assert!(!ui.frame().contains("form"));
//! }
//! ```
//!
//! Every action lets the test scheduler run what it started before it
//! returns. Time does not pass on its own: [`Harness::wait_until`] advances
//! the scheduler's clock, which is what timers and animations read.
//!
//! # Painted output
//!
//! Frames cannot be rasterised here on Windows. The test platform renders
//! offscreen only through a headless renderer, and the toolkit provides one
//! for macOS (Metal) and Linux (wgpu) alone; the Direct3D renderer needs a real
//! window. Image snapshots are therefore not offered. What a frame painted is
//! read from its scene instead: [`Harness::paint`] lists its quads, and
//! [`Harness::fill_at`] composes the solid fills and borders over a point, the
//! colour a pixel probe would read before text, icons, paths and shadows are
//! drawn on top. Rounded corners are treated as square.

use crate::Scheme;
use crate::automation::{self, Rect, Tree, TreeNode};
use gpui_kit::base::Root;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, ExternalPaths, FileDropEvent, Global,
    Hsla, InputEvent as _, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, PlatformInput, Point, Quad, Render, Rgba, ScrollDelta, ScrollEvent, Size,
    TestAppContext, TouchPhase, Window, point, px, size,
};
use std::time::Duration;

/// How long [`Harness::wait_until`] waits, in the scheduler's time.
pub const DEFAULT_WAIT: Duration = Duration::from_secs(5);
/// The step by which a wait advances the scheduler's clock.
const WAIT_STEP: Duration = Duration::from_millis(10);
/// Pointer moves between the two ends of a drag, so handlers see it travel.
const DRAG_STEPS: u32 = 4;

/// The window a view is mounted in.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub size: Size<Pixels>,
    pub scheme: Scheme,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            size: size(px(1280.), px(800.)),
            scheme: Scheme::Dark,
        }
    }
}

impl Options {
    /// A window of this size, in logical pixels, in the dark scheme.
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            size: size(px(width), px(height)),
            ..Self::default()
        }
    }

    pub fn scheme(mut self, scheme: Scheme) -> Self {
        self.scheme = scheme;
        self
    }
}

/// Marks an application whose toolkit is ready, so a second window neither
/// loads the fonts nor binds the toolkit's keys again.
struct Ready;

impl Global for Ready {}

/// Prepares the toolkit and the design system once, and installs `scheme`.
pub fn init(cx: &TestAppContext, scheme: Scheme) {
    cx.update(|cx| {
        if !cx.has_global::<Ready>() {
            gpui_kit::init(cx);
            crate::fonts::load(cx);
            cx.set_global(Ready);
        }
        crate::Theme::set(scheme, cx);
    });
}

/// Where an input lands: the centre of a node, or a point of the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Node(String),
    Point(Point<Pixels>),
}

impl From<&str> for Target {
    fn from(id: &str) -> Self {
        Self::Node(id.to_string())
    }
}

impl From<String> for Target {
    fn from(id: String) -> Self {
        Self::Node(id)
    }
}

impl From<&String> for Target {
    fn from(id: &String) -> Self {
        Self::Node(id.clone())
    }
}

impl From<Point<Pixels>> for Target {
    fn from(position: Point<Pixels>) -> Self {
        Self::Point(position)
    }
}

/// A view mounted in a headless window, driven like a person would.
pub struct Harness<V: 'static> {
    cx: TestAppContext,
    window: AnyWindowHandle,
    view: Entity<V>,
    /// Where the pointer is.
    pointer: Point<Pixels>,
    /// The button a press holds down, until it is released.
    held: Option<MouseButton>,
}

impl<V: Render> Harness<V> {
    /// Opens a window and mounts the view `build` returns inside the
    /// toolkit's root, as the application does.
    pub fn mount(
        cx: &TestAppContext,
        options: Options,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
    ) -> Self {
        init(cx, options.scheme);
        let mut cx = cx.clone();
        let mut view = None;
        let window = cx.open_window(options.size, |window, cx| {
            let content = build(window, cx);
            view = Some(content.clone());
            Root::new(content, window, cx)
        });
        let mut harness = Self {
            cx,
            window: window.into(),
            view: view.expect("the window built its content"),
            // Outside the window until the test moves it.
            pointer: point(px(-1.), px(-1.)),
            held: None,
        };
        harness.settle();
        harness
    }
}

impl<V: 'static> Harness<V> {
    pub fn window(&self) -> AnyWindowHandle {
        self.window
    }

    pub fn view(&self) -> &Entity<V> {
        &self.view
    }

    /// The test context, for what the harness does not cover.
    pub fn cx(&mut self) -> &mut TestAppContext {
        &mut self.cx
    }

    /// Changes the view directly, then lets what it started run. Prefer
    /// input: this is for arranging state no input can reach.
    pub fn update<R>(
        &mut self,
        change: impl FnOnce(&mut V, &mut Window, &mut Context<V>) -> R,
    ) -> R {
        let view = self.view.clone();
        let result =
            self.in_window(|window, cx| view.update(cx, |view, cx| change(view, window, cx)));
        self.settle();
        result
    }

    /// Reads the view.
    pub fn read<R>(&mut self, read: impl FnOnce(&V, &App) -> R) -> R {
        let view = self.view.clone();
        self.cx.update(|cx| read(view.read(cx), cx))
    }

    /// Runs every task that can run now, without letting time pass.
    pub fn settle(&mut self) {
        self.cx.run_until_parked();
    }

    /// Lets `duration` of the scheduler's time pass, then runs what it woke:
    /// timers fire and transitions move, since motion reads this clock.
    pub fn advance(&mut self, duration: Duration) {
        self.cx.executor().advance_clock(duration);
        self.settle();
    }

    /// Draws a complete frame and returns the tree it left.
    pub fn frame(&mut self) -> Tree {
        self.settle();
        self.in_window(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
            automation::snapshot(window)
        })
    }

    /// Draws only what changed since the last frame, so cached views are
    /// replayed, and returns the tree it left.
    pub fn redraw(&mut self) -> Tree {
        self.settle();
        self.in_window(|window, cx| {
            window.draw(cx).clear(cx);
            automation::snapshot(window)
        })
    }

    /// The node with this id in a fresh frame. A missing id fails the test
    /// and names the ids most like it.
    #[track_caller]
    pub fn find(&mut self, id: &str) -> TreeNode {
        self.frame().expect(id).clone()
    }

    pub fn try_find(&mut self, id: &str) -> Option<TreeNode> {
        self.frame().get(id).cloned()
    }

    /// Draws frames, letting the scheduler's time pass, until `condition`
    /// holds for one of them, which is returned. Fails after [`DEFAULT_WAIT`]
    /// of that time, saying what it waited for.
    #[track_caller]
    pub fn wait_until(&mut self, what: &str, condition: impl FnMut(&Tree) -> bool) -> Tree {
        self.wait_until_within(DEFAULT_WAIT, what, condition)
    }

    #[track_caller]
    pub fn wait_until_within(
        &mut self,
        timeout: Duration,
        what: &str,
        mut condition: impl FnMut(&Tree) -> bool,
    ) -> Tree {
        let mut waited = Duration::ZERO;
        loop {
            let tree = self.frame();
            if condition(&tree) {
                return tree;
            }
            if waited >= timeout {
                let ids: Vec<&str> = tree.nodes.iter().map(|node| node.id.as_ref()).collect();
                panic!("waited {timeout:?} for {what}; the last frame held {ids:?}");
            }
            let step = WAIT_STEP.min(timeout - waited);
            self.cx.executor().advance_clock(step);
            waited += step;
        }
    }

    // Pointer.

    /// Moves the pointer over the target.
    #[track_caller]
    pub fn hover(&mut self, target: impl Into<Target>) {
        let position = self.locate(target.into());
        self.move_to(position);
        self.settle();
    }

    /// Presses and releases the primary button on the target.
    #[track_caller]
    pub fn click(&mut self, target: impl Into<Target>) {
        self.click_with(target.into(), MouseButton::Left, 1);
    }

    #[track_caller]
    pub fn double_click(&mut self, target: impl Into<Target>) {
        self.click_with(target.into(), MouseButton::Left, 2);
    }

    #[track_caller]
    pub fn right_click(&mut self, target: impl Into<Target>) {
        self.click_with(target.into(), MouseButton::Right, 1);
    }

    /// Moves to the target and presses `button` there, without releasing it.
    #[track_caller]
    pub fn mouse_down(&mut self, target: impl Into<Target>, button: MouseButton) {
        let position = self.locate(target.into());
        self.move_to(position);
        self.button(button, position, 1, true);
        self.settle();
    }

    /// Moves to the target and releases `button` there.
    #[track_caller]
    pub fn mouse_up(&mut self, target: impl Into<Target>, button: MouseButton) {
        let position = self.locate(target.into());
        self.move_to(position);
        self.button(button, position, 1, false);
        self.settle();
    }

    /// Presses the primary button on `from`, moves to `to` in a few steps
    /// with the button held, and releases it there. Both ends are found
    /// before the drag starts.
    #[track_caller]
    pub fn drag(&mut self, from: impl Into<Target>, to: impl Into<Target>) {
        let start = self.locate(from.into());
        let end = self.locate(to.into());
        self.move_to(start);
        self.button(MouseButton::Left, start, 1, true);
        for step in 1..=DRAG_STEPS {
            let progress = step as f32 / DRAG_STEPS as f32;
            self.move_to(point(
                start.x + (end.x - start.x) * progress,
                start.y + (end.y - start.y) * progress,
            ));
            self.settle();
        }
        self.button(MouseButton::Left, end, 1, false);
        self.settle();
    }

    /// Scrolls by `delta` pixels over the target. A negative `y` reveals
    /// what is below, as a wheel turned toward the person does.
    #[track_caller]
    pub fn scroll(&mut self, target: impl Into<Target>, delta: Point<Pixels>) {
        let position = self.locate(target.into());
        self.move_to(position);
        self.dispatch(
            ScrollEvent {
                position,
                delta: ScrollDelta::Pixels(delta),
                modifiers: Modifiers::default(),
                touch_phase: TouchPhase::Moved,
                ..ScrollEvent::default()
            }
            .to_platform_input(),
        );
        self.settle();
    }

    /// Drags paths from the system's file manager over the target, as the
    /// platform reports it: they enter the window there and stay.
    #[track_caller]
    pub fn drag_files_over(&mut self, target: impl Into<Target>, paths: &[std::path::PathBuf]) {
        let position = self.locate(target.into());
        self.files_enter(position, paths);
        self.settle();
    }

    /// Moves files dragged from the file manager to the target.
    #[track_caller]
    pub fn drag_files_to(&mut self, target: impl Into<Target>) {
        let position = self.locate(target.into());
        self.dispatch(FileDropEvent::Pending { position }.to_platform_input());
        self.pointer = position;
        self.settle();
    }

    /// The files dragged over the window leave it without a drop.
    pub fn files_leave(&mut self) {
        self.dispatch(FileDropEvent::Exited.to_platform_input());
        self.settle();
    }

    /// Drops paths from the file manager on the target: they enter the
    /// window there and drop, as Windows reports a drop.
    #[track_caller]
    pub fn drop_files(&mut self, target: impl Into<Target>, paths: &[std::path::PathBuf]) {
        let position = self.locate(target.into());
        self.files_enter(position, paths);
        self.dispatch(FileDropEvent::Submit { position }.to_platform_input());
        self.settle();
    }

    fn files_enter(&mut self, position: Point<Pixels>, paths: &[std::path::PathBuf]) {
        self.dispatch(
            FileDropEvent::Entered {
                position,
                paths: ExternalPaths(paths.to_vec().into()),
            }
            .to_platform_input(),
        );
        self.dispatch(FileDropEvent::Pending { position }.to_platform_input());
        self.pointer = position;
    }

    #[track_caller]
    fn click_with(&mut self, target: Target, button: MouseButton, count: usize) {
        let position = self.locate(target);
        self.move_to(position);
        for click_count in 1..=count {
            self.button(button, position, click_count, true);
            self.button(button, position, click_count, false);
        }
        self.settle();
    }

    /// The window point a target designates: a node's centre, from a fresh
    /// frame. A node that is painted but cannot be seen cannot be aimed at.
    #[track_caller]
    fn locate(&mut self, target: Target) -> Point<Pixels> {
        match target {
            Target::Point(position) => position,
            Target::Node(id) => {
                let node = self.find(&id);
                assert!(
                    !node.states.clipped,
                    "node `{id}` is painted outside the visible area: bring it into view first"
                );
                node.bounds.center()
            }
        }
    }

    fn move_to(&mut self, position: Point<Pixels>) {
        self.dispatch(
            MouseMoveEvent {
                position,
                pressed_button: self.held,
                modifiers: Modifiers::default(),
            }
            .to_platform_input(),
        );
        self.pointer = position;
    }

    fn button(&mut self, button: MouseButton, position: Point<Pixels>, count: usize, down: bool) {
        let event = if down {
            self.held = Some(button);
            MouseDownEvent {
                button,
                position,
                modifiers: Modifiers::default(),
                click_count: count,
                first_mouse: false,
            }
            .to_platform_input()
        } else {
            self.held = None;
            MouseUpEvent {
                button,
                position,
                modifiers: Modifiers::default(),
                click_count: count,
            }
            .to_platform_input()
        };
        self.dispatch(event);
    }

    fn dispatch(&mut self, event: PlatformInput) {
        self.in_window(|window, cx| {
            window.dispatch_event(event, cx);
        });
    }

    // Keyboard.

    /// Presses keys as the platform delivers them, then releases them (see
    /// [`crate::keyboard::press`]: a control key such as Enter reaches the
    /// bindings only, never the text). `keys` is a space-separated list in
    /// the toolkit's notation, such as `ctrl-k` or `down down enter`.
    #[track_caller]
    pub fn press(&mut self, keys: &str) {
        let os = self.cx.update(|cx| cx.platform_info().os);
        for source in keys.split_whitespace() {
            let keystroke = Keystroke::parse_with_os(source, os)
                .unwrap_or_else(|error| panic!("`{source}` is not a keystroke: {error}"));
            self.in_window(|window, cx| crate::keyboard::press(window, keystroke, cx));
            self.settle();
        }
    }

    /// Inserts text into the focused element in one piece, as an input
    /// method or a paste does (see [`crate::keyboard::insert_text`]).
    /// Returns false when nothing focused takes text.
    pub fn insert_text(&mut self, text: &str) -> bool {
        let taken = self.in_window(|window, cx| crate::keyboard::insert_text(window, text, cx));
        self.settle();
        taken
    }

    /// Types text into whatever has the keyboard focus, one character at a
    /// time, through the window's keystroke dispatch.
    pub fn type_text(&mut self, text: &str) {
        for character in text.chars() {
            let key = match character {
                ' ' => "space".to_string(),
                '\n' => "enter".to_string(),
                '\t' => "tab".to_string(),
                other => other.to_lowercase().to_string(),
            };
            let keystroke = Keystroke {
                modifiers: Modifiers::default(),
                key,
                key_char: Some(character.to_string()),
            };
            self.in_window(|window, cx| {
                window.dispatch_keystroke(keystroke, cx);
            });
        }
        self.settle();
    }

    // Painted output.

    /// The quads of a fresh frame, in the order they are drawn.
    pub fn paint(&mut self) -> Vec<Paint> {
        self.frame();
        self.in_window(|window, _| {
            let scale = window.scale_factor();
            window
                .painted_quads()
                .iter()
                .map(|quad| Paint::of(quad, scale))
                .collect()
        })
    }

    /// The quads of a fresh frame that cover part of a node.
    #[track_caller]
    pub fn paint_within(&mut self, id: &str) -> Vec<Paint> {
        let area = self.find(id).bounds;
        self.paint()
            .into_iter()
            .filter(|paint| {
                paint
                    .visible()
                    .is_some_and(|visible| overlaps(&visible, &area))
            })
            .collect()
    }

    /// The colour a fresh frame's fills and borders compose at the target,
    /// over a transparent window. Text, icons, paths and shadows are not
    /// included; see the module documentation.
    #[track_caller]
    pub fn fill_at(&mut self, target: impl Into<Target>) -> Rgba {
        let position = self.locate(target.into());
        let (x, y) = (position.x.as_f32(), position.y.as_f32());
        self.paint()
            .iter()
            .fold(Rgba::default(), |below, paint| match paint.color_at(x, y) {
                Some(color) => over(below, color.into()),
                None => below,
            })
    }

    fn in_window<R>(&mut self, act: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        self.cx
            .update_window(self.window, |_, window, cx| act(window, cx))
            .expect("the test window is open")
    }
}

/// One quad of a painted frame, in logical pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Paint {
    pub bounds: Rect,
    /// The part of the window the quad is clipped to.
    pub clip: Rect,
    /// The solid fill, or `None` for a gradient or a pattern.
    pub fill: Option<Hsla>,
    pub border_color: Hsla,
    /// Border widths: top, right, bottom, left.
    pub border_widths: [f32; 4],
    /// Corner radii: top left, top right, bottom right, bottom left.
    pub corner_radii: [f32; 4],
}

impl Paint {
    fn of(quad: &Quad, scale: f32) -> Self {
        let rect = |bounds: &gpui_kit::Bounds<gpui_kit::ScaledPixels>| Rect {
            x: bounds.origin.x.as_f32() / scale,
            y: bounds.origin.y.as_f32() / scale,
            width: bounds.size.width.as_f32() / scale,
            height: bounds.size.height.as_f32() / scale,
        };
        let widths = &quad.border_widths;
        let radii = &quad.corner_radii;
        Self {
            bounds: rect(&quad.bounds),
            clip: rect(&quad.content_mask.bounds),
            fill: quad.background.as_solid(),
            border_color: quad.border_color,
            border_widths: [widths.top, widths.right, widths.bottom, widths.left]
                .map(|width| width.as_f32() / scale),
            corner_radii: [
                radii.top_left,
                radii.top_right,
                radii.bottom_right,
                radii.bottom_left,
            ]
            .map(|radius| radius.as_f32() / scale),
        }
    }

    /// The part of the quad that shows, if any.
    pub fn visible(&self) -> Option<Rect> {
        intersection(&self.bounds, &self.clip)
    }

    /// What the quad paints at a point: its border colour within the
    /// border, its fill inside, nothing outside or where it is clipped.
    pub fn color_at(&self, x: f32, y: f32) -> Option<Hsla> {
        let visible = self.visible()?;
        if !visible.contains(point(px(x), px(y))) {
            return None;
        }
        let [top, right, bottom, left] = self.border_widths;
        let bounds = &self.bounds;
        let in_border = y < bounds.y + top
            || x >= bounds.x + bounds.width - right
            || y >= bounds.y + bounds.height - bottom
            || x < bounds.x + left;
        let fill = self.fill.filter(|fill| fill.a > 0.);
        if in_border && self.border_color.a > 0. {
            let border = Rgba::from(self.border_color);
            Some(match fill {
                Some(fill) => over(fill.into(), border).into(),
                None => self.border_color,
            })
        } else {
            fill
        }
    }
}

fn intersection(a: &Rect, b: &Rect) -> Option<Rect> {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    let right = (a.x + a.width).min(b.x + b.width);
    let bottom = (a.y + a.height).min(b.y + b.height);
    (right > x && bottom > y).then_some(Rect {
        x,
        y,
        width: right - x,
        height: bottom - y,
    })
}

fn overlaps(a: &Rect, b: &Rect) -> bool {
    intersection(a, b).is_some()
}

/// `top` composed over `below`, both with straight alpha.
fn over(below: Rgba, top: Rgba) -> Rgba {
    let alpha = top.a + below.a * (1. - top.a);
    if alpha <= 0. {
        return Rgba::default();
    }
    let channel = |top_channel: f32, below_channel: f32| {
        (top_channel * top.a + below_channel * below.a * (1. - top.a)) / alpha
    };
    Rgba {
        r: channel(top.r, below.r),
        g: channel(top.g, below.g),
        b: channel(top.b, below.b),
        a: alpha,
    }
}

/// Whether two colours are equal within `tolerance` on every channel,
/// from 0 to 1: painted colours pass through conversions that round.
pub fn same_color(a: impl Into<Rgba>, b: impl Into<Rgba>, tolerance: f32) -> bool {
    let (a, b) = (a.into(), b.into());
    [(a.r, b.r), (a.g, b.g), (a.b, b.b), (a.a, b.a)]
        .iter()
        .all(|(a, b)| (a - b).abs() <= tolerance)
}
