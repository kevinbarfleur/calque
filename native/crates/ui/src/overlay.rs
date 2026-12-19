//! The overlay host: where menus, popovers, dialogs, toasts and tooltips are
//! drawn, and the rules they share.
//!
//! # Drawn at the window root
//!
//! An overlay is declared where its owner renders it, next to its trigger,
//! but it is drawn in the window's deferred pass: after the whole window,
//! outside every pane's clipping, in the order of its [`Layer`]. A menu opened
//! in a pane can therefore cover the sidebar or the other pane, and a dialog
//! sits above every menu. An overlay opened from inside another one (a
//! submenu, a menu in a dialog) is drawn just above it, whatever its layer.
//! It keeps its owner's place in the key dispatch, so the keys it does not
//! handle reach the owner, and its automation nodes stay in the owner's
//! subtree.
//!
//! # Placement
//!
//! A surface hangs from an [`Anchor`], the bounds of its trigger measured on
//! every frame or a point, on a preferred [`Side`]. It flips to the opposite
//! side when it does not fit there, and shifts along both axes to stay inside
//! the window ([`place`]).
//!
//! # Light dismissal
//!
//! A press outside an open overlay closes it, unless it lands on its anchor
//! (the trigger toggles it itself) or inside an overlay of the same window
//! opened after it, such as its submenu ([`Slot::dismisses`]). Escape and the
//! return of the keyboard to the trigger belong to the surfaces themselves
//! ([`crate::menu`], [`crate::popover`]).
//!
//! # Motion
//!
//! A surface arrives and leaves with the menu presence: a 120 ms fade while it
//! travels 4 px toward its anchor (MOT-25, [`Appearance::menu`]). A surface
//! whose anchor or content changes while it shows glides to its new place and
//! size in 220 ms (MOT-24, PRM-28) instead of jumping: the shared chip popover.
//! Under reduced motion the travel and the glide adopt their target at once;
//! the fades keep their timing (see [`crate::motion`]).

pub(crate) mod stage;
#[cfg(test)]
mod view_tests;

use crate::motion::{Appearance, Progress, Timing, curve, duration, policy};
use crate::tokens::space;
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Div, Element, ElementId, Global,
    GlobalElementId, HitboxBehavior, InspectorElementId, IntoElement, LayoutId, ParentElement as _,
    Pixels, Point, Size, Style, Styled as _, Window, WindowId, canvas, div, point, px, size,
};
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Instant;

/// Kept between a surface and the window's edges.
const MARGIN: Pixels = space::MD;

/// Why an overlay asks its owner to close it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dismiss {
    /// An entry was chosen.
    Chosen,
    Escape,
    /// A press landed outside it.
    Outside,
    /// Tab moved the keyboard on.
    Tab,
}

/// Marks an application whose overlay keys are bound.
struct KeysBound;

impl Global for KeysBound {}

/// Binds the keys of menus and popovers, once per application. They bind
/// themselves as they draw, so an application, a test or the gallery needs
/// no setup.
pub fn bind_keys(cx: &mut App) {
    if cx.has_global::<KeysBound>() {
        return;
    }
    cx.set_global(KeysBound);
    let mut bindings = crate::menu::bindings();
    bindings.extend(crate::popover::bindings());
    cx.bind_keys(bindings);
}

/// The paint priorities of two neighbouring layers are this far apart, which
/// leaves room for overlays nested inside one another between them.
const LAYER_STEP: usize = 1_000;

/// Which kind of overlay a surface is, from the lowest to the highest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// Menus and popovers.
    Popover,
    Dialog,
    Toast,
    Tooltip,
}

impl Layer {
    /// The layer's paint priority among the window's deferred draws, far
    /// above the toolkit's own popups.
    pub fn priority(self) -> usize {
        (self as usize + 1) * LAYER_STEP
    }
}

/// The paint priority of an overlay of `layer` opened inside one drawn at
/// `enclosing` (zero outside any overlay): its layer's, or just above the
/// overlay it came from when that one is higher.
pub fn priority(layer: Layer, enclosing: usize) -> usize {
    layer.priority().max(enclosing + 1)
}

/// The side of its anchor a surface is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    pub fn opposite(self) -> Self {
        match self {
            Self::Top => Self::Bottom,
            Self::Bottom => Self::Top,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    fn is_vertical(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }

    /// The direction from the surface toward its anchor, one unit long.
    pub fn toward_anchor(self) -> Point<f32> {
        match self {
            Self::Top => point(0., 1.),
            Self::Bottom => point(0., -1.),
            Self::Left => point(1., 0.),
            Self::Right => point(-1., 0.),
        }
    }
}

/// Which edges of the surface and its anchor line up, along the side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

/// Where a surface goes relative to its anchor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub side: Side,
    pub align: Align,
    /// The gap between the anchor and the surface.
    pub offset: Pixels,
    /// A shift along the anchor's edge, such as a submenu raised so that its
    /// first row meets the row that opened it.
    pub shift: Pixels,
}

impl Placement {
    /// On `side`, aligned with the anchor's start, 6 px away (PRM-24).
    pub fn new(side: Side) -> Self {
        Self {
            side,
            align: Align::Start,
            offset: space::SM,
            shift: px(0.),
        }
    }

    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub fn offset(mut self, offset: Pixels) -> Self {
        self.offset = offset;
        self
    }

    pub fn shift(mut self, shift: Pixels) -> Self {
        self.shift = shift;
        self
    }
}

impl Default for Placement {
    fn default() -> Self {
        Self::new(Side::Bottom)
    }
}

/// The room between `anchor` and the edge of `area` on `side`.
fn room(anchor: Bounds<Pixels>, area: Bounds<Pixels>, side: Side, offset: Pixels) -> Pixels {
    match side {
        Side::Top => anchor.top() - offset - area.top(),
        Side::Bottom => area.bottom() - anchor.bottom() - offset,
        Side::Left => anchor.left() - offset - area.left(),
        Side::Right => area.right() - anchor.right() - offset,
    }
}

/// Keeps `start..start + length` inside `low..high`, the start first when it
/// cannot fit.
fn clamp(start: Pixels, length: Pixels, low: Pixels, high: Pixels) -> Pixels {
    start.min(high - length).max(low)
}

/// Where a surface of `size` goes beside `anchor`, inside `area`, and the side
/// it ended on. The preferred side wins when the surface fits there, then the
/// opposite one, then whichever has more room; the surface then shifts along
/// both axes to stay inside `area`.
pub fn place(
    anchor: Bounds<Pixels>,
    size: Size<Pixels>,
    area: Bounds<Pixels>,
    placement: Placement,
) -> (Bounds<Pixels>, Side) {
    let Placement {
        side: preferred,
        align,
        offset,
        shift,
    } = placement;
    let need = |side: Side| {
        if side.is_vertical() {
            size.height
        } else {
            size.width
        }
    };
    let fits = |side: Side| need(side) <= room(anchor, area, side, offset);
    let opposite = preferred.opposite();
    let roomier = room(anchor, area, opposite, offset) > room(anchor, area, preferred, offset);
    let side = if !fits(preferred) && (fits(opposite) || roomier) {
        opposite
    } else {
        preferred
    };

    let along = |start: Pixels, end: Pixels, length: Pixels| match align {
        Align::Start => start + shift,
        Align::Center => (start + end - length) / 2. + shift,
        Align::End => end - length + shift,
    };
    let origin = match side {
        Side::Top => point(
            along(anchor.left(), anchor.right(), size.width),
            anchor.top() - offset - size.height,
        ),
        Side::Bottom => point(
            along(anchor.left(), anchor.right(), size.width),
            anchor.bottom() + offset,
        ),
        Side::Left => point(
            anchor.left() - offset - size.width,
            along(anchor.top(), anchor.bottom(), size.height),
        ),
        Side::Right => point(
            anchor.right() + offset,
            along(anchor.top(), anchor.bottom(), size.height),
        ),
    };
    let origin = point(
        clamp(origin.x, size.width, area.left(), area.right()),
        clamp(origin.y, size.height, area.top(), area.bottom()),
    );
    (Bounds::new(origin, size), side)
}

/// What a surface hangs from: the bounds of its trigger, measured on every
/// frame, or a point such as where a right click landed. Clones share it.
#[derive(Clone, Default)]
pub struct Anchor(Rc<Cell<Option<Bounds<Pixels>>>>);

impl Anchor {
    pub fn new() -> Self {
        Self::default()
    }

    /// An anchor at a window point, for a menu opened under the pointer.
    pub fn at(position: Point<Pixels>) -> Self {
        let anchor = Self::new();
        anchor.point(position);
        anchor
    }

    /// Moves the anchor to a window point.
    pub fn point(&self, position: Point<Pixels>) {
        self.0
            .set(Some(Bounds::new(position, size(px(0.), px(0.)))));
    }

    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.0.get()
    }

    /// Wraps `trigger` so that its bounds are measured into this anchor on
    /// every frame, before any overlay is placed.
    pub fn track(&self, trigger: impl IntoElement) -> Div {
        div()
            .relative()
            .flex_none()
            .child(trigger)
            .child(self.measure())
    }

    /// Measures its parent, which must be positioned, into this anchor.
    pub fn measure(&self) -> impl IntoElement + use<> {
        let cell = self.0.clone();
        canvas(move |bounds, _, _| cell.set(Some(bounds)), |_, _, _, _| {})
            .absolute()
            .top_0()
            .left_0()
            .size_full()
    }
}

impl std::fmt::Debug for Anchor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_tuple("Anchor")
            .field(&self.0.get())
            .finish()
    }
}

/// A surface moving from one place and size to another.
#[derive(Clone, Debug)]
struct Glide {
    from: Bounds<Pixels>,
    to: Bounds<Pixels>,
    progress: Progress,
}

impl Glide {
    fn at(&self, now: Instant) -> Bounds<Pixels> {
        lerp(self.from, self.to, self.progress.value(now))
    }
}

/// `from` moved `amount` of the way to `to`, origin and size alike.
fn lerp(from: Bounds<Pixels>, to: Bounds<Pixels>, amount: f32) -> Bounds<Pixels> {
    let mix = |a: Pixels, b: Pixels| a + (b - a) * amount;
    Bounds::new(
        point(
            mix(from.origin.x, to.origin.x),
            mix(from.origin.y, to.origin.y),
        ),
        size(
            mix(from.size.width, to.size.width),
            mix(from.size.height, to.size.height),
        ),
    )
}

/// Where a surface is drawn from one frame to the next: in place, or gliding
/// toward a new place.
#[derive(Clone, Debug, Default)]
struct Course {
    shown: Option<Bounds<Pixels>>,
    glide: Option<Glide>,
}

impl Course {
    /// Where to draw the surface at `now`, given where it belongs. It glides
    /// when `moved` says its anchor or content changed while it showed, and
    /// motion is allowed; a glide under way turns toward a new target from
    /// where it is. Otherwise it is drawn where it belongs.
    fn advance(
        &mut self,
        target: Bounds<Pixels>,
        moved: bool,
        animates: bool,
        now: Instant,
    ) -> Bounds<Pixels> {
        let gliding = self
            .glide
            .as_ref()
            .filter(|glide| animates && glide.progress.is_moving(now))
            .cloned();
        let shown = match (gliding, self.shown) {
            (Some(glide), _) if glide.to == target => glide.at(now),
            (Some(glide), _) => self.start(glide.at(now), target, now),
            (None, Some(shown)) if moved && animates && shown != target => {
                self.start(shown, target, now)
            }
            _ => {
                self.glide = None;
                target
            }
        };
        self.shown = Some(shown);
        shown
    }

    fn start(&mut self, from: Bounds<Pixels>, to: Bounds<Pixels>, now: Instant) -> Bounds<Pixels> {
        let mut progress = Progress::at(0., now);
        progress.head_for(
            1.,
            &Timing::new(duration::CHIP_GLIDE, curve::OUT_QUINT),
            now,
        );
        self.glide = Some(Glide { from, to, progress });
        from
    }

    fn is_moving(&self, now: Instant) -> bool {
        self.glide
            .as_ref()
            .is_some_and(|glide| glide.progress.is_moving(now))
    }
}

/// What the host knows of one overlay: where it takes input, what anchors it
/// and where it is drawn. The surface keeps it up to date on every frame; its
/// owner keeps it for as long as it renders the overlay. Clones share it.
#[derive(Clone)]
pub struct Slot(Rc<SlotState>);

struct SlotState {
    /// The window it is drawn in, once it is.
    window: Cell<Option<WindowId>>,
    /// When the overlay last opened, among every overlay of the thread.
    order: Cell<u64>,
    /// Where the surface takes input this frame; `None` while it is closed
    /// or leaving.
    bounds: Cell<Option<Bounds<Pixels>>>,
    anchor: Cell<Option<Bounds<Pixels>>>,
    course: RefCell<Course>,
}

thread_local! {
    /// The overlays owners render, open or not.
    static SLOTS: RefCell<Vec<Weak<SlotState>>> = const { RefCell::new(Vec::new()) };
    static NEXT_ORDER: Cell<u64> = const { Cell::new(0) };
    /// The priority of the overlay being prepainted, so that one opened
    /// inside it is drawn above it.
    static ENCLOSING: Cell<usize> = const { Cell::new(0) };
}

fn next_order() -> u64 {
    NEXT_ORDER.with(|next| {
        let order = next.get() + 1;
        next.set(order);
        order
    })
}

impl Default for Slot {
    fn default() -> Self {
        Self::new()
    }
}

impl Slot {
    pub fn new() -> Self {
        let state = Rc::new(SlotState {
            window: Cell::new(None),
            order: Cell::new(next_order()),
            bounds: Cell::new(None),
            anchor: Cell::new(None),
            course: RefCell::new(Course::default()),
        });
        SLOTS.with(|slots| {
            let mut slots = slots.borrow_mut();
            slots.retain(|slot| slot.strong_count() > 0);
            slots.push(Rc::downgrade(&state));
        });
        Self(state)
    }

    /// Records that the overlay opens now: it is then above every overlay
    /// opened before it, for presses.
    pub fn opened(&self) {
        self.0.order.set(next_order());
    }

    /// Where the surface takes input, while it is open.
    pub fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.0.bounds.get()
    }

    /// Records that the surface is not drawn this frame: it takes no press
    /// and starts afresh where it next shows.
    pub fn hide(&self) {
        self.0.bounds.set(None);
        *self.0.course.borrow_mut() = Course::default();
    }

    /// Whether a press at `position` closes this overlay: it lands outside
    /// the surface and its anchor, and outside every open overlay of the
    /// window opened after this one.
    pub fn dismisses(&self, position: Point<Pixels>) -> bool {
        let own = &self.0;
        let later: Vec<Bounds<Pixels>> = SLOTS.with(|slots| {
            slots
                .borrow()
                .iter()
                .filter_map(Weak::upgrade)
                .filter(|slot| {
                    slot.window.get() == own.window.get() && slot.order.get() > own.order.get()
                })
                .filter_map(|slot| slot.bounds.get())
                .collect()
        });
        dismisses(own.bounds.get(), own.anchor.get(), &later, position)
    }
}

/// The rule of [`Slot::dismisses`], on plain bounds.
fn dismisses(
    own: Option<Bounds<Pixels>>,
    anchor: Option<Bounds<Pixels>>,
    later: &[Bounds<Pixels>],
    position: Point<Pixels>,
) -> bool {
    let inside = |bounds: Option<Bounds<Pixels>>| bounds.is_some_and(|b| b.contains(&position));
    !inside(own) && !inside(anchor) && !later.iter().any(|b| b.contains(&position))
}

/// A surface to draw at the window root: a chrome (its fill, edge and shadow)
/// sized to where the surface is drawn, its content at its own size, and the
/// content it replaces while that fades out.
pub struct Surface {
    id: ElementId,
    slot: Slot,
    anchor: Anchor,
    placement: Placement,
    travel: f32,
    live: bool,
    moved: bool,
    chrome: AnyElement,
    content: AnyElement,
    outgoing: Option<AnyElement>,
    priority: Rc<Cell<usize>>,
}

impl Surface {
    /// `id` names the surface among its owner's elements; `slot` is the
    /// overlay's, which its owner keeps; `chrome` is drawn at the surface's
    /// size and `content` at its own.
    pub fn new(
        id: impl Into<ElementId>,
        slot: &Slot,
        anchor: &Anchor,
        chrome: impl IntoElement,
        content: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            slot: slot.clone(),
            anchor: anchor.clone(),
            placement: Placement::default(),
            travel: 0.,
            live: true,
            moved: false,
            chrome: chrome.into_any_element(),
            content: content.into_any_element(),
            outgoing: None,
            priority: Rc::default(),
        }
    }

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// The share of the arrival travel still to cover, from 1 (at the start
    /// of an entrance) to 0 (in place). See [`travel`].
    pub fn travel(mut self, travel: f32) -> Self {
        self.travel = travel;
        self
    }

    /// Whether the surface takes input. A leaving surface does not.
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    /// Glides from where it was drawn, because its anchor or its content
    /// changed while it showed.
    pub fn moved(mut self, moved: bool) -> Self {
        self.moved = moved;
        self
    }

    /// The content being replaced, drawn under the new one while it fades.
    pub fn outgoing(mut self, outgoing: Option<AnyElement>) -> Self {
        self.outgoing = outgoing;
        self
    }
}

/// The share of the arrival travel a presence frame still has to cover, from
/// its offset: 1 as an entrance starts, 0 in place and under reduced motion.
pub fn travel(offset: Point<Pixels>) -> f32 {
    let full = Appearance::menu().offset.y;
    (offset.y / full).clamp(0., 1.)
}

/// How far a surface travels as it arrives (MOT-25, 12-gaps 1).
fn travel_distance() -> Pixels {
    Appearance::menu().offset.y.abs()
}

/// An overlay in its owner's tree: it takes no room there and draws its
/// surface at the window root, at its layer's priority.
pub struct Overlay {
    layer: Layer,
    surface: Option<AnyElement>,
    priority: Rc<Cell<usize>>,
}

impl Overlay {
    pub fn new(layer: Layer, surface: Surface) -> Self {
        let priority = surface.priority.clone();
        Self {
            layer,
            surface: Some(surface.into_any_element()),
            priority,
        }
    }
}

impl Element for Overlay {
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
        let surface = self.surface.as_mut().expect("laid out once");
        (surface.request_layout(window, cx), ())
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
        let priority = priority(self.layer, ENCLOSING.with(Cell::get));
        self.priority.set(priority);
        let surface = self.surface.take().expect("prepainted once");
        window.defer_draw(surface, window.element_offset(), priority, None);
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

/// What a surface placed in its prepaint, for its paint.
pub struct Placed {
    viewport: Option<Bounds<Pixels>>,
}

impl Element for Surface {
    type RequestLayoutState = ();
    type PrepaintState = Placed;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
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
        // Nothing in the owner's flow: the parts are laid out on their own
        // once the surface is placed.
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
    ) -> Placed {
        let slot = &self.slot.0;
        let Some(anchor) = self.anchor.bounds() else {
            // The trigger has not been measured yet: nothing to hang from.
            slot.bounds.set(None);
            return Placed { viewport: None };
        };
        let natural = self.content.layout_as_root(
            size(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
            window,
            cx,
        );
        let viewport = window.viewport_size();
        let area = Bounds::new(
            point(MARGIN, MARGIN),
            size(
                (viewport.width - MARGIN * 2.).max(px(0.)),
                (viewport.height - MARGIN * 2.).max(px(0.)),
            ),
        );
        let (target, side) = place(anchor, natural, area, self.placement);
        let now = cx.background_executor().now();
        let animates = !policy::reduced(cx);
        let (shown, moving) = {
            let mut course = slot.course.borrow_mut();
            let shown = course.advance(target, self.moved, animates, now);
            (shown, course.is_moving(now))
        };
        if moving {
            window.request_animation_frame();
        }
        let toward = side.toward_anchor();
        let travel = travel_distance() * self.travel;
        let origin = shown.origin + point(travel * toward.x, travel * toward.y);
        let drawn = Bounds::new(origin, shown.size);

        slot.window.set(Some(window.window_handle().window_id()));
        slot.anchor.set(Some(anchor));
        slot.bounds.set(self.live.then_some(drawn));
        if self.live {
            // Ahead of the parts: what the surface covers is the surface's.
            window.insert_hitbox(drawn, HitboxBehavior::BlockMouse);
        }

        self.chrome.layout_as_root(
            size(
                AvailableSpace::Definite(shown.size.width),
                AvailableSpace::Definite(shown.size.height),
            ),
            window,
            cx,
        );
        self.chrome.prepaint_at(origin, window, cx);

        let enclosing = ENCLOSING.with(|enclosing| enclosing.replace(self.priority.get()));
        window.with_content_mask(Some(ContentMask { bounds: drawn }), |window| {
            if let Some(outgoing) = &mut self.outgoing {
                outgoing.layout_as_root(
                    size(AvailableSpace::MaxContent, AvailableSpace::MaxContent),
                    window,
                    cx,
                );
                outgoing.prepaint_at(origin, window, cx);
            }
            self.content.prepaint_at(origin, window, cx);
        });
        ENCLOSING.with(|cell| cell.set(enclosing));
        Placed {
            viewport: Some(drawn),
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        placed: &mut Placed,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(viewport) = placed.viewport else {
            return;
        };
        self.chrome.paint(window, cx);
        window.with_content_mask(Some(ContentMask { bounds: viewport }), |window| {
            if let Some(outgoing) = &mut self.outgoing {
                outgoing.paint(window, cx);
            }
            self.content.paint(window, cx);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    fn window() -> Bounds<Pixels> {
        bounds(8., 8., 784., 584.)
    }

    fn popup(width: f32, height: f32) -> Size<Pixels> {
        size(px(width), px(height))
    }

    #[test]
    fn a_surface_takes_its_preferred_side_when_it_fits() {
        let trigger = bounds(100., 500., 80., 24.);
        let (placed, side) = place(
            trigger,
            popup(180., 120.),
            window(),
            Placement::new(Side::Top),
        );
        assert_eq!(side, Side::Top);
        assert_eq!(placed, bounds(100., 500. - 6. - 120., 180., 120.));
        let (placed, side) = place(trigger, popup(180., 40.), window(), Placement::default());
        assert_eq!(side, Side::Bottom);
        assert_eq!(placed.origin, point(px(100.), px(530.)));
    }

    #[test]
    fn a_surface_flips_when_its_side_has_no_room() {
        // Near the top, a menu meant to open above opens below.
        let trigger = bounds(100., 20., 80., 24.);
        let (placed, side) = place(
            trigger,
            popup(180., 120.),
            window(),
            Placement::new(Side::Top),
        );
        assert_eq!(side, Side::Bottom);
        assert_eq!(placed.top(), px(50.));
        // A submenu at the right edge opens on the left.
        let row = bounds(700., 200., 90., 28.);
        let (placed, side) = place(
            row,
            popup(180., 100.),
            window(),
            Placement::new(Side::Right),
        );
        assert_eq!(side, Side::Left);
        assert_eq!(placed.right(), px(700. - 6.));
    }

    #[test]
    fn without_room_on_either_side_the_roomier_one_wins() {
        let trigger = bounds(100., 250., 80., 24.);
        let (_, side) = place(
            trigger,
            popup(180., 400.),
            window(),
            Placement::new(Side::Top),
        );
        // 236 px above against 316 below.
        assert_eq!(side, Side::Bottom);
        let (placed, _) = place(
            trigger,
            popup(180., 400.),
            window(),
            Placement::new(Side::Top),
        );
        assert_eq!(
            placed.bottom(),
            window().bottom(),
            "shifted inside the window"
        );
    }

    #[test]
    fn a_surface_shifts_to_stay_inside_the_window() {
        let trigger = bounds(760., 300., 30., 24.);
        let (placed, _) = place(trigger, popup(180., 100.), window(), Placement::default());
        assert_eq!(placed.right(), window().right());
        let trigger = bounds(0., 300., 30., 24.);
        let (placed, _) = place(
            trigger,
            popup(180., 100.),
            window(),
            Placement::default().align(Align::End),
        );
        assert_eq!(placed.left(), window().left());
        // Wider than the window: its start stays in view.
        let (placed, _) = place(trigger, popup(900., 100.), window(), Placement::default());
        assert_eq!(placed.left(), window().left());
    }

    #[test]
    fn alignment_and_shift_line_the_surface_up_with_its_anchor() {
        let trigger = bounds(200., 300., 100., 24.);
        let size = popup(40., 30.);
        let at = |align| place(trigger, size, window(), Placement::default().align(align)).0;
        assert_eq!(at(Align::Start).left(), px(200.));
        assert_eq!(at(Align::Center).left(), px(230.));
        assert_eq!(at(Align::End).right(), px(300.));
        let raised = place(
            trigger,
            size,
            window(),
            Placement::new(Side::Right).offset(px(0.)).shift(-space::XS),
        )
        .0;
        assert_eq!(raised.origin, point(px(300.), px(296.)));
    }

    #[test]
    fn layers_stack_in_order_and_nested_overlays_rise_above_their_parent() {
        assert!(Layer::Popover.priority() < Layer::Dialog.priority());
        assert!(Layer::Dialog.priority() < Layer::Toast.priority());
        assert!(Layer::Toast.priority() < Layer::Tooltip.priority());
        // The toolkit's own popups draw at 100.
        assert!(Layer::Popover.priority() > 100);
        let menu = priority(Layer::Popover, 0);
        assert_eq!(menu, Layer::Popover.priority());
        assert_eq!(priority(Layer::Popover, menu), menu + 1, "a submenu");
        let dialog = priority(Layer::Dialog, 0);
        assert!(
            priority(Layer::Popover, dialog) > dialog,
            "a menu in a dialog"
        );
        assert_eq!(priority(Layer::Dialog, menu), dialog);
    }

    #[test]
    fn a_press_dismisses_only_outside_the_surface_its_anchor_and_later_overlays() {
        let surface = Some(bounds(100., 100., 180., 120.));
        let trigger = Some(bounds(100., 230., 80., 24.));
        let submenu = [bounds(280., 120., 160., 80.)];
        let at = |x: f32, y: f32| point(px(x), px(y));
        assert!(!dismisses(surface, trigger, &submenu, at(150., 150.)));
        assert!(!dismisses(surface, trigger, &submenu, at(120., 240.)));
        assert!(!dismisses(surface, trigger, &submenu, at(300., 150.)));
        assert!(dismisses(surface, trigger, &submenu, at(600., 400.)));
        assert!(dismisses(surface, trigger, &[], at(300., 150.)));
    }

    #[test]
    fn the_travel_share_runs_from_one_to_zero() {
        let full = Appearance::menu().offset;
        assert_eq!(travel(full), 1.);
        assert_eq!(travel(point(px(0.), px(0.))), 0.);
        assert_eq!(travel(point(px(0.), full.y / 2.)), 0.5);
        assert_eq!(travel_distance(), px(4.));
    }

    #[test]
    fn a_moved_surface_glides_to_its_new_place_and_size() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let (model, effort) = (
            bounds(100., 300., 280., 120.),
            bounds(220., 380., 180., 60.),
        );
        let mut course = Course::default();
        assert_eq!(course.advance(model, false, true, t0), model);
        // Its content changes while it shows: it starts where it was.
        assert_eq!(course.advance(effort, true, true, t0), model);
        let midway = course.advance(effort, false, true, t0 + ms(60));
        assert!(midway.left() > model.left() && midway.left() < effort.left());
        assert!(midway.size.height < model.size.height && midway.size.height > effort.size.height);
        assert!(course.is_moving(t0 + ms(60)));
        assert_eq!(course.advance(effort, false, true, t0 + ms(220)), effort);
        assert!(!course.is_moving(t0 + ms(220)));
    }

    #[test]
    fn a_glide_turns_toward_a_new_target_from_where_it_is() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        let (a, b, c) = (
            bounds(0., 0., 100., 100.),
            bounds(200., 0., 100., 100.),
            bounds(0., 200., 100., 100.),
        );
        let mut course = Course::default();
        course.advance(a, false, true, t0);
        course.advance(b, true, true, t0);
        let turning = course.advance(b, false, true, t0 + ms(50));
        assert_eq!(course.advance(c, false, true, t0 + ms(50)), turning);
        assert_eq!(course.advance(c, false, true, t0 + ms(270)), c);
    }

    #[test]
    fn without_motion_or_without_a_move_the_surface_jumps() {
        let t0 = Instant::now();
        let (a, b) = (bounds(0., 0., 100., 100.), bounds(200., 0., 100., 50.));
        let mut course = Course::default();
        course.advance(a, false, true, t0);
        assert_eq!(course.advance(b, true, false, t0), b, "reduced motion");
        // A trigger that moves with the layout is followed at once.
        assert_eq!(course.advance(a, false, true, t0), a);
        // A glide in flight lands when motion becomes reduced.
        course.advance(b, true, true, t0);
        assert_eq!(
            course.advance(b, false, false, t0 + Duration::from_millis(10)),
            b
        );
    }
}
