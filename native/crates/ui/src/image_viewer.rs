//! The image viewer: an image of a chat opens over the whole window and
//! pages through the chat's images (SHR-22, PRM-70, F-104).
//!
//! # Anatomy
//!
//! - Veil: the whole window under the viewer's veil, dark in both schemes
//!   ([`Colors::viewer_scrim`]), taking every press.
//! - Stage: the window less [`metrics::VIEWER_INSET`] at the sides (room
//!   for the paging buttons) and above and below (the counter, the close
//!   button). The image is drawn whole, in the largest box of its own
//!   aspect ratio that fits the stage ([`contain`]), centred; it fits again
//!   whenever the window changes size. Until its size is known the box is
//!   the whole stage, so nothing moves when it decodes.
//! - Counter: "Image n of total", a capsule on the floating surface centred
//!   [`metrics::VIEWER_EDGE`] under the window's top.
//! - Close: a floating round button with a cross, at the top trailing
//!   corner, [`metrics::VIEWER_EDGE`] from both edges.
//! - Previous and next: floating round buttons with chevrons, centred on the
//!   window's height, at its leading and trailing edges. At the first image
//!   Previous is disabled, at the last Next is: the set does not wrap.
//!
//! # States
//!
//! - Loading: the image is read and decoded off the interface thread; the
//!   stage shows the loader once its 200 ms have passed, and the stage is
//!   busy.
//! - Shown: the image, contained.
//! - Unavailable: the file cannot be read or decoded. In place of the image
//!   a card on the floating surface says "Preview unavailable" and why
//!   (SHR-22's alert, drawn in place so paging goes on).
//! - Leaving: it keeps what it showed, takes no input and has no automation
//!   node, while it fades out.
//! - The buttons carry the floating icon button's states (hover, pressed,
//!   focus ring, disabled).
//!
//! # Keys and focus
//!
//! Opening takes the keyboard into the viewer, and Tab stays inside it.
//! Left and Right page, Escape closes; a press on the veil closes too.
//! Closing gives the keyboard back to the trigger, found by its automation
//! id, or to what had it before.
//!
//! # Motion
//!
//! The viewer fades in and out over 120 ms ease-out (09-gaps 11), in place;
//! paging swaps the image at once. Reduced motion keeps the fade, which
//! moves nothing. Zoom and pan are not built (09-gaps 11: later).
//!
//! # Automation
//!
//! The viewer is the node `<id>`, a modal dialog named "Image viewer". In
//! it: `<id>.image` (region "Image n of total", valued by the image's name,
//! busy while it loads, described "Preview unavailable" and the reason when
//! it cannot be shown), `<id>.counter` (text), `<id>.close`,
//! `<id>.previous`, `<id>.next` (icon buttons with their commands), and the
//! veil `<id>.scrim`.

use crate::automation::{Automation as _, Node, Role};
use crate::icon::{IconButton, IconButtonVariant, Symbol};
use crate::interaction::child_id;
use crate::loader::Loader;
use crate::metrics::{
    VIEWER_COUNTER_PADDING, VIEWER_COUNTER_TEXT, VIEWER_EDGE, VIEWER_INSET, VIEWER_MESSAGE_WIDTH,
};
use crate::motion::{Appearance, presence};
use crate::overlay::Layer;
use crate::overlay::stage::give_back;
use crate::theme::{ActiveTheme as _, Elevate as _, Elevation};
use crate::tokens::{ControlSize, radius, space, text};
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, FocusHandle, FontWeight, ImgResourceLoader,
    InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ObjectFit, ParentElement as _,
    Pixels, RenderImage, RenderOnce, Resource, SharedString, Size, Stateful, Styled as _,
    StyledImage as _, Window, actions, anchored, deferred, div, img, point, px, size,
};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

/// The key context of an open viewer.
pub const CONTEXT: &str = "ImageViewer";
/// What the viewer is called.
pub const LABEL: &str = "Image viewer";
/// What an image that cannot be shown says (SHR-22).
pub const UNAVAILABLE: &str = "Preview unavailable";
/// Why, when the file cannot be read or decoded.
pub const UNREADABLE: &str = "This file could not be read as an image.";
/// What the loader says.
pub const LOADING: &str = "Loading the image";
pub const PREVIOUS: &str = "Previous image";
pub const NEXT: &str = "Next image";
pub const CLOSE: &str = "Close the image";

actions!(image_viewer, [Close, Previous, Next]);

/// Binds the viewer's keys, once per application.
pub fn bind_keys(cx: &mut App) {
    struct Bound;
    impl gpui_kit::Global for Bound {}
    if cx.has_global::<Bound>() {
        return;
    }
    cx.set_global(Bound);
    cx.bind_keys([
        KeyBinding::new("escape", Close, Some(CONTEXT)),
        KeyBinding::new("left", Previous, Some(CONTEXT)),
        KeyBinding::new("right", Next, Some(CONTEXT)),
    ]);
}

/// "Image n of total", n counted from 1.
pub fn counter(index: usize, total: usize) -> String {
    format!("Image {} of {total}", index + 1)
}

/// The largest box of `natural`'s aspect ratio that fits `room`, so the
/// image is never cropped (PRM-70's `containedImageSize`). An image of no
/// size takes the whole room.
pub fn contain(natural: Size<f32>, room: Size<Pixels>) -> Size<Pixels> {
    if natural.width <= 0. || natural.height <= 0. {
        return room;
    }
    let scale = (room.width.as_f32() / natural.width).min(room.height.as_f32() / natural.height);
    size(px(natural.width * scale), px(natural.height * scale))
}

/// The stage: the window less the viewer's insets, never negative.
pub fn stage(viewport: Size<Pixels>) -> Size<Pixels> {
    let (sides, ends) = VIEWER_INSET;
    size(
        (viewport.width - sides * 2.).max(px(0.)),
        (viewport.height - ends * 2.).max(px(0.)),
    )
}

/// One image of the set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewerImage {
    pub path: PathBuf,
    /// Its name, the stage's value.
    pub name: SharedString,
}

impl ViewerImage {
    pub fn new(path: impl Into<PathBuf>, name: impl Into<SharedString>) -> Self {
        Self {
            path: path.into(),
            name: name.into(),
        }
    }
}

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// What the viewer shows, kept while it leaves.
#[derive(Clone)]
struct Shown {
    image: ViewerImage,
    index: usize,
    total: usize,
    trigger: Option<SharedString>,
}

struct ViewerState {
    container: FocusHandle,
    open: bool,
    shown: Option<Shown>,
    previous_focus: Option<FocusHandle>,
}

/// The viewer. The owner says on every frame whether it is open and which
/// image it shows, renders it with `open(false)` once it closes so it can
/// leave, and moves through the set from [`ImageViewer::on_previous`] and
/// [`ImageViewer::on_next`].
#[derive(IntoElement)]
pub struct ImageViewer {
    id: SharedString,
    open: bool,
    image: Option<ViewerImage>,
    index: usize,
    total: usize,
    trigger: Option<SharedString>,
    commands: [Option<SharedString>; 3],
    on_close: Option<Handler>,
    on_previous: Option<Handler>,
    on_next: Option<Handler>,
}

impl ImageViewer {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            open: false,
            image: None,
            index: 0,
            total: 0,
            trigger: None,
            commands: [None, None, None],
            on_close: None,
            on_previous: None,
            on_next: None,
        }
    }

    /// Open on `image`, the one at `index` of a set of `total`.
    pub fn showing(mut self, image: ViewerImage, index: usize, total: usize) -> Self {
        self.open = true;
        self.image = Some(image);
        self.index = index;
        self.total = total.max(index + 1);
        self
    }

    /// The automation id of the element that opened the viewer: it gets
    /// the keyboard back when the viewer closes.
    pub fn trigger(mut self, id: impl Into<SharedString>) -> Self {
        self.trigger = Some(id.into());
        self
    }

    /// The commands Close, Previous and Next run, from the application's
    /// command table.
    pub fn commands(
        mut self,
        close: impl Into<SharedString>,
        previous: impl Into<SharedString>,
        next: impl Into<SharedString>,
    ) -> Self {
        self.commands = [Some(close.into()), Some(previous.into()), Some(next.into())];
        self
    }

    /// Escape, a press on the veil or the close button.
    pub fn on_close(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// Left, or the previous button; never asked at the first image.
    pub fn on_previous(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_previous = Some(Rc::new(handler));
        self
    }

    /// Right, or the next button; never asked at the last image.
    pub fn on_next(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_next = Some(Rc::new(handler));
        self
    }
}

/// What reading an image gave so far.
enum Picture {
    Loading,
    Unavailable,
    Shown(Arc<RenderImage>),
}

/// The image at `path`, read and decoded off the interface thread; the
/// window draws again once it is.
pub fn picture_of(
    path: &Path,
    window: &mut Window,
    cx: &mut App,
) -> Option<Result<Arc<RenderImage>, ()>> {
    let resource = Resource::Path(Arc::from(path));
    window
        .use_asset::<ImgResourceLoader>(&resource, cx)
        .map(|read| read.map_err(|_| ()))
}

fn picture(path: &Path, window: &mut Window, cx: &mut App) -> Picture {
    match picture_of(path, window, cx) {
        None => Picture::Loading,
        Some(Ok(image)) => Picture::Shown(image),
        Some(Err(())) => Picture::Unavailable,
    }
}

/// A capsule or card on the floating surface.
fn plate(colors: &crate::theme::Colors) -> Div {
    div().elevated(Elevation::Floating, colors)
}

impl ImageViewer {
    fn button(
        &self,
        key: &str,
        face: impl Into<crate::icon::Face>,
        label: &'static str,
        command: Option<SharedString>,
        // `None` while the viewer leaves, or when the button is disabled.
        handler: Option<Handler>,
        disabled: bool,
    ) -> IconButton {
        let mut button = IconButton::new(format!("{}.{key}", self.id), face, label)
            .variant(IconButtonVariant::Floating)
            .size(ControlSize::Large)
            .disabled(disabled)
            .on_click(move |_, window, cx| {
                if let Some(handler) = handler.as_ref().filter(|_| !disabled) {
                    handler(window, cx);
                }
            });
        if let Some(command) = command {
            button = button.command(command);
        }
        button
    }
}

impl RenderOnce for ImageViewer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        bind_keys(cx);
        let element = ElementId::Name(self.id.clone());
        let state = window.use_keyed_state(element.clone(), cx, |_, cx| ViewerState {
            container: cx.focus_handle(),
            open: false,
            shown: None,
            previous_focus: None,
        });
        let wanted = self.image.clone().map(|image| Shown {
            image,
            index: self.index,
            total: self.total,
            trigger: self.trigger.clone(),
        });
        let open = self.open && wanted.is_some();
        let (was_open, container) = {
            let state = state.read(cx);
            (state.open, state.container.clone())
        };
        state.update(cx, |state, _| {
            state.open = open;
            if let Some(wanted) = wanted.filter(|_| open) {
                state.shown = Some(wanted);
            }
        });
        if open && !was_open {
            let focused = window.focused(cx);
            state.update(cx, |state, _| state.previous_focus = focused);
            let container = container.clone();
            window.defer(cx, move |window, cx| window.focus(&container, cx));
        } else if !open && was_open {
            let focused = window.focused(cx);
            if container.contains_focused(window, cx) || focused.is_none() {
                let (trigger, previous) = state.update(cx, |state, _| {
                    (
                        state.shown.as_ref().and_then(|shown| shown.trigger.clone()),
                        state.previous_focus.take(),
                    )
                });
                window.defer(cx, move |window, cx| {
                    give_back(trigger.as_deref(), previous.as_ref(), window, cx)
                });
            }
        } else if open && window.focused(cx).is_none() {
            let container = container.clone();
            window.defer(cx, move |window, cx| window.focus(&container, cx));
        }

        let frame = presence(
            child_id(&element, "veil"),
            open,
            &Appearance::viewer(),
            window,
            cx,
        );
        let shown = state.read(cx).shown.clone().filter(|_| frame.is_drawn());
        let Some(shown) = shown else {
            state.update(cx, |state, _| state.shown = None);
            return div().absolute().into_any_element();
        };
        let live = open;
        let colors = cx.theme().colors;
        let viewport = window.viewport_size();
        let room = stage(viewport);
        let picture = picture(&shown.image.path, window, cx);
        let counter_text: SharedString = counter(shown.index, shown.total).into();

        // The image, contained in the stage and centred in the window.
        let (content, natural): (AnyElement, Option<Size<f32>>) = match &picture {
            Picture::Shown(image) => {
                let natural = image.size(0);
                let natural = size(natural.width.0 as f32, natural.height.0 as f32);
                (
                    img(image.clone())
                        .size_full()
                        .object_fit(ObjectFit::Contain)
                        .into_any_element(),
                    Some(natural),
                )
            }
            Picture::Loading => (
                Loader::new(format!("{}.loading", self.id))
                    .label(LOADING)
                    .into_any_element(),
                None,
            ),
            Picture::Unavailable => (
                plate(&colors)
                    .rounded(radius::CARD)
                    .p(space::XL)
                    .max_w(VIEWER_MESSAGE_WIDTH)
                    .flex()
                    .flex_col()
                    .gap(space::XS)
                    .child(
                        div()
                            .text_size(text::TITLE.0)
                            .line_height(text::TITLE.1)
                            .font_weight(FontWeight::BOLD)
                            .text_color(colors.text)
                            .child(UNAVAILABLE),
                    )
                    .child(
                        div()
                            .text_size(text::BODY.0)
                            .line_height(text::BODY.1)
                            .text_color(colors.text_secondary)
                            .child(UNREADABLE),
                    )
                    .into_any_element(),
                None,
            ),
        };
        let boxed = natural.map_or(room, |natural| contain(natural, room));
        let mut image_node = Node::new(
            format!("{}.image", self.id),
            Role::Region,
            counter_text.clone(),
        )
        .value(shown.image.name.clone())
        .busy(matches!(picture, Picture::Loading));
        if matches!(picture, Picture::Unavailable) {
            image_node = image_node.description(format!("{UNAVAILABLE}. {UNREADABLE}"));
        }
        let image = div()
            .id(child_id(&element, "image"))
            .absolute()
            .left((viewport.width - boxed.width) / 2.)
            .top((viewport.height - boxed.height) / 2.)
            .w(boxed.width)
            .h(boxed.height)
            .flex()
            .items_center()
            .justify_center()
            // A press on the image is not a press on the veil.
            .occlude()
            .child(content);
        let image = if live {
            image.automation(image_node).into_any_element()
        } else {
            image.into_any_element()
        };

        // The chrome takes its presses: they are not presses on the veil.
        let counter = plate(&colors)
            .occlude()
            .rounded(radius::PILL)
            .py(VIEWER_COUNTER_PADDING.0)
            .px(VIEWER_COUNTER_PADDING.1)
            .text_size(VIEWER_COUNTER_TEXT.0)
            .line_height(VIEWER_COUNTER_TEXT.1)
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text)
            .child(counter_text.clone());
        let counter = div()
            .absolute()
            .top(VIEWER_EDGE)
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(if live {
                counter
                    .automation(Node::new(
                        format!("{}.counter", self.id),
                        Role::Text,
                        counter_text,
                    ))
                    .into_any_element()
            } else {
                counter.into_any_element()
            });

        let [close_command, previous_command, next_command] = self.commands.clone();
        let first = shown.index == 0;
        let last = shown.index + 1 >= shown.total;
        let close = self.button(
            "close",
            Symbol::Close,
            CLOSE,
            close_command,
            self.on_close.clone().filter(|_| live),
            false,
        );
        let previous = self.button(
            "previous",
            crate::icon::IconName::ChevronLeft,
            PREVIOUS,
            previous_command,
            self.on_previous.clone().filter(|_| live),
            first,
        );
        let next = self.button(
            "next",
            crate::icon::IconName::ChevronRight,
            NEXT,
            next_command,
            self.on_next.clone().filter(|_| live),
            last,
        );
        let middle = |side: Div| side.absolute().top_0().bottom_0().flex().items_center();
        // A button's press is not a press on the veil under it.
        let held = |button: IconButton| div().occlude().rounded(radius::PILL).child(button);

        let veil = div()
            .id(child_id(&element, "scrim"))
            .absolute()
            .inset_0()
            .bg(colors.viewer_scrim);
        let veil = match self.on_close.clone().filter(|_| live) {
            Some(close) => closing_veil(veil, close, &self.id),
            None => veil.into_any_element(),
        };

        let root = div()
            .id(child_id(&element, "root"))
            .relative()
            .w(viewport.width)
            .h(viewport.height)
            .opacity(frame.opacity)
            .child(veil)
            .child(image)
            .child(counter)
            .child(middle(div().left(VIEWER_EDGE)).child(held(previous)))
            .child(middle(div().right(VIEWER_EDGE)).child(held(next)))
            .child(
                div()
                    .absolute()
                    .top(VIEWER_EDGE)
                    .right(VIEWER_EDGE)
                    .child(held(close)),
            );
        let root = if live {
            let keys = Keys {
                close: self.on_close.clone(),
                previous: self.on_previous.clone().filter(|_| !first),
                next: self.on_next.clone().filter(|_| !last),
            };
            let node = Node::new(self.id.clone(), Role::Dialog, LABEL)
                .modal(true)
                .focus(&container, window);
            live_root(root, keys, node, child_id(&element, "trap"), &container)
        } else {
            crate::automation::inert(root.child(div().absolute().inset_0().occlude()))
                .into_any_element()
        };
        deferred(anchored().position(point(px(0.), px(0.))).child(root))
            .with_priority(Layer::Dialog.priority())
            .into_any_element()
    }
}

/// What the viewer's keys ask for.
struct Keys {
    close: Option<Handler>,
    previous: Option<Handler>,
    next: Option<Handler>,
}

/// The veil of an open viewer: a press on it closes the viewer.
fn closing_veil(veil: Stateful<Div>, close: Handler, id: &SharedString) -> AnyElement {
    veil.occlude()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            close(window, cx);
        })
        .automation(Node::new(format!("{id}.scrim"), Role::Region, "Backdrop"))
        .into_any_element()
}

/// The open viewer's root: its keys, its node, and the keyboard kept
/// inside it.
fn live_root(
    root: Stateful<Div>,
    keys: Keys,
    node: Node,
    trap: ElementId,
    container: &FocusHandle,
) -> AnyElement {
    let Keys {
        close,
        previous,
        next,
    } = keys;
    let run = |handler: &Option<Handler>, window: &mut Window, cx: &mut App| {
        if let Some(handler) = handler {
            handler(window, cx);
        }
    };
    root.key_context(CONTEXT)
        .on_action(move |_: &Close, window, cx| run(&close, window, cx))
        .on_action(move |_: &Previous, window, cx| run(&previous, window, cx))
        .on_action(move |_: &Next, window, cx| run(&next, window, cx))
        .automation(node)
        .focus_trap(trap, container)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_counter_counts_from_one() {
        assert_eq!(counter(0, 3), "Image 1 of 3");
        assert_eq!(counter(2, 3), "Image 3 of 3");
    }

    #[test]
    fn an_image_is_contained_never_cropped() {
        let room = size(px(800.), px(600.));
        // Wider than the room: as wide as the room.
        assert_eq!(contain(size(1600., 400.), room), size(px(800.), px(200.)));
        // Taller: as high.
        assert_eq!(contain(size(300., 1200.), room), size(px(150.), px(600.)));
        // Small: the largest box that fits, as the reference sizes it.
        assert_eq!(contain(size(40., 30.), room), size(px(800.), px(600.)));
        // No size: the whole room.
        assert_eq!(contain(size(0., 0.), room), room);
    }

    #[test]
    fn the_stage_leaves_room_for_the_chrome_and_never_goes_negative() {
        let (sides, ends) = VIEWER_INSET;
        assert_eq!(
            stage(size(px(1000.), px(800.))),
            size(px(1000.) - sides * 2., px(800.) - ends * 2.)
        );
        assert_eq!(stage(size(px(40.), px(40.))), size(px(0.), px(0.)));
    }
}
