//! What toasts and the undo pill share: drawing at the window root at an
//! overlay layer's priority, waking their owner when their store changes,
//! and when their dwell holds.

use crate::automation;
use crate::interaction::child_id;
use crate::overlay::{self, Layer};
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, Entity, FocusHandle,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Point, SharedString, Size,
    Style, Subscription, Window, size,
};

/// Where content goes: from the window's size and the content's own, its
/// top left corner in window coordinates.
type Position = Box<dyn Fn(Size<Pixels>, Size<Pixels>) -> Point<Pixels>>;

/// Content drawn at the window root, above every pane, in the window's
/// deferred pass at `layer`'s priority (see [`crate::overlay`]). It takes no
/// room in its owner's tree.
pub(crate) struct Pinned {
    layer: Layer,
    root: Option<AnyElement>,
}

impl Pinned {
    pub fn new(
        layer: Layer,
        content: impl IntoElement,
        position: impl Fn(Size<Pixels>, Size<Pixels>) -> Point<Pixels> + 'static,
    ) -> Self {
        let root = Root {
            content: content.into_any_element(),
            position: Box::new(position),
        };
        Self {
            layer,
            root: Some(root.into_any_element()),
        }
    }
}

impl Element for Pinned {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let root = self.root.as_mut().expect("laid out once");
        (root.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        let root = self.root.take().expect("prepainted once");
        // Toasts and the pill never open from inside another overlay.
        let priority = overlay::priority(self.layer, 0);
        window.defer_draw(root, window.element_offset(), priority, None);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) {
    }
}

/// The deferred part: laid out on its own at its natural size, then placed
/// in window coordinates.
struct Root {
    content: AnyElement,
    position: Position,
}

impl Element for Root {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            position: gpui_kit::Position::Absolute,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let natural = self.content.layout_as_root(
            size(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
            window,
            cx,
        );
        let origin = (self.position)(window.viewport_size(), natural);
        self.content.prepaint_at(origin, window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.content.paint(window, cx);
    }
}

/// Wakes the view being rendered whenever `store` changes, for as long as
/// the element named `id` is drawn.
pub(crate) fn follow<T: 'static>(
    id: &ElementId,
    store: &Entity<T>,
    window: &mut Window,
    cx: &mut App,
) {
    let view = window.current_view();
    let store = store.clone();
    window.use_keyed_state(child_id(id, "follow"), cx, move |_, cx| -> Subscription {
        App::observe(cx, &store, move |_, cx| cx.notify(view))
    });
}

/// Whether a dwell holds: while the pointer rests on the notice, while the
/// keyboard is in one of its controls, and while its window is in the
/// background.
pub(crate) fn holds(hovered: bool, keyboard_in: bool, window: &Window) -> bool {
    hovered || keyboard_in || !window.is_window_active()
}

/// Whether the keyboard is in one of the controls with these automation ids,
/// as the last frame drew them. Asking the controls, rather than tracking
/// focus on the notice, keeps a press on the notice from taking the keyboard
/// from where the person was typing.
pub(crate) fn keyboard_in(ids: &[SharedString], window: &Window) -> bool {
    ids.iter().any(|id| {
        automation::focus_handle(window, id).is_some_and(|handle| handle.is_focused(window))
    })
}

/// Gives the keyboard back to `previous`, or to nothing, when it is in one of
/// the controls with these ids: a notice that ends must not leave the
/// keyboard in a control that is gone.
pub(crate) fn give_back(
    ids: &[SharedString],
    previous: Option<&FocusHandle>,
    window: &mut Window,
    cx: &mut App,
) {
    if keyboard_in(ids, window) {
        match previous {
            Some(previous) => window.focus(previous, cx),
            None => window.blur(cx),
        }
    }
}
