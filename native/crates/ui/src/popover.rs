//! A popover: a panel of any content that opens from a trigger (PRM-32),
//! and the shared chip popover that glides from one trigger to the next
//! (PRM-28, CHP-16, MOT-24).
//!
//! # Anatomy
//!
//! The menu's surface around the owner's content: the overlay fill, a
//! hairline edge, the popover shadow, radius 10 and padding 4, 6 px from its
//! anchor. The content brings its own layout and sizes.
//!
//! # Keys and focus
//!
//! Opening gives the popover the keyboard, which its content can pass to its
//! own controls. Escape closes it, a press outside closes it (see the
//! [overlay host](crate::overlay)), and closing gives the keyboard back to
//! the trigger, found by its automation id, or to what had it before.
//!
//! # Motion
//!
//! A 120 ms fade with 4 px of travel toward the anchor. A popover shared by
//! a row of triggers is one popover whose content and anchor change: while it
//! shows, it glides to the new trigger and size in 220 ms as the old content
//! fades out (160 ms) and the new one fades in (220 ms). Under reduced motion
//! the glide and the travel jump and the fades keep their timing.
//!
//! # Automation
//!
//! The surface is a `dialog` node, a non-modal dialog, with the id the owner
//! gives; the content declares its own nodes. A leaving popover has no node.
//!
//! # Use
//!
//! The owner controls the popover: it says when it is open and closes it
//! from [`Popover::on_close`].

use crate::automation::{Automation as _, Node, Role};
use crate::interaction::child_id;
use crate::overlay::stage::{Change, Stage, appear, give_back};
use crate::overlay::{self, Anchor, Dismiss, Layer, Overlay, Placement, Slot, Surface};
use crate::theme::{ActiveTheme as _, Elevate as _, Elevation};
use crate::tokens::{radius, space};
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    KeyBinding, MouseDownEvent, ParentElement as _, RenderOnce, SharedString, Stateful,
    Styled as _, Window, actions, div,
};
use std::rc::Rc;

/// The key context of an open popover.
pub const CONTEXT: &str = "OverlayPopover";

actions!(overlay_popover, [Close]);

pub(crate) fn bindings() -> Vec<KeyBinding> {
    vec![KeyBinding::new("escape", Close, Some(CONTEXT))]
}

/// Builds a popover's content on each frame.
pub type Content = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

type OnClose = Rc<dyn Fn(&Dismiss, &mut Window, &mut App)>;

/// What a popover shows, kept for its exit.
#[derive(Clone)]
struct Shown {
    node: SharedString,
    label: SharedString,
    content: Content,
    anchor: Anchor,
    placement: Placement,
    trigger: Option<SharedString>,
}

#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    open: bool,
    node: Option<(SharedString, SharedString)>,
    content: Option<Content>,
    anchor: Option<Anchor>,
    placement: Placement,
    trigger: Option<SharedString>,
    on_close: Option<OnClose>,
}

impl Popover {
    /// `id` names the popover's state among its owner's elements. Triggers
    /// that share one popover, such as a row of chips, share one id.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            open: false,
            node: None,
            content: None,
            anchor: None,
            placement: Placement::default(),
            trigger: None,
            on_close: None,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// What the popover shows: `node` is its automation id, `label` its
    /// name, and `content` builds it on each frame. A change of `node` while
    /// it shows glides and crossfades.
    pub fn content(
        mut self,
        node: impl Into<SharedString>,
        label: impl Into<SharedString>,
        content: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.node = Some((node.into(), label.into()));
        self.content = Some(Rc::new(content));
        self
    }

    pub fn anchor(mut self, anchor: &Anchor) -> Self {
        self.anchor = Some(anchor.clone());
        self
    }

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// The automation id of the control that opens the popover: it gets the
    /// keyboard back when the popover closes.
    pub fn trigger(mut self, id: impl Into<SharedString>) -> Self {
        self.trigger = Some(id.into());
        self
    }

    /// Asked to close: Escape, or a press outside.
    pub fn on_close(mut self, close: impl Fn(&Dismiss, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(close));
        self
    }

    fn wanted(&mut self) -> Option<Shown> {
        if !self.open {
            return None;
        }
        let (node, label) = self.node.take()?;
        Some(Shown {
            node,
            label,
            content: self.content.take()?,
            anchor: self.anchor.take()?,
            placement: self.placement,
            trigger: self.trigger.take(),
        })
    }
}

struct PopoverState {
    focus: FocusHandle,
    stage: Stage<Shown>,
    slot: Slot,
}

/// Closes a popover for `reason`, giving the keyboard back unless a press
/// outside put it elsewhere.
fn close(
    state: &Entity<PopoverState>,
    shown: &Shown,
    on_close: Option<&OnClose>,
    reason: Dismiss,
    window: &mut Window,
    cx: &mut App,
) {
    if reason != Dismiss::Outside {
        let previous = state.read(cx).stage.previous_focus().cloned();
        give_back(shown.trigger.as_deref(), previous.as_ref(), window, cx);
    }
    if let Some(close) = on_close {
        close(&reason, window, cx);
    }
}

/// An open popover's content: it holds the keyboard, closes on Escape and on
/// a press outside, and names itself.
fn live(
    content: Stateful<Div>,
    state: &Entity<PopoverState>,
    shown: &Shown,
    on_close: Option<OnClose>,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let focus = state.read(cx).focus.clone();
    let (escape, outside) = (
        (state.clone(), shown.clone(), on_close.clone()),
        (state.clone(), shown.clone(), on_close),
    );
    content
        .track_focus(&focus)
        .key_context(CONTEXT)
        .on_action(move |_: &Close, window, cx| {
            let (state, shown, on_close) = &escape;
            close(state, shown, on_close.as_ref(), Dismiss::Escape, window, cx)
        })
        .on_mouse_down_out(move |event: &MouseDownEvent, window, cx| {
            let (state, shown, on_close) = &outside;
            if state.read(cx).slot.dismisses(event.position) {
                close(
                    state,
                    shown,
                    on_close.as_ref(),
                    Dismiss::Outside,
                    window,
                    cx,
                )
            }
        })
        .automation(
            Node::new(shown.node.clone(), Role::Dialog, shown.label.clone()).focus(&focus, window),
        )
        .into_any_element()
}

impl RenderOnce for Popover {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        overlay::bind_keys(cx);
        let now = cx.background_executor().now();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| PopoverState {
            focus: cx.focus_handle(),
            stage: Stage::new(now),
            slot: Slot::new(),
        });
        let wanted = self.wanted();
        let open = wanted.is_some();
        let was_open = state.read(cx).stage.is_open();
        let (frame, showing) = appear(&self.id, was_open, open, window, cx);
        state.update(cx, |state, cx| {
            let change = state
                .stage
                .sync(wanted, showing, |a, b| a.node == b.node, now);
            if matches!(change, Change::Opened | Change::Switched) {
                state.slot.opened();
            }
            let focus = state.focus.clone();
            let trigger = state.stage.shown().and_then(|shown| shown.trigger.clone());
            state
                .stage
                .follow_focus(change, &focus, trigger, window, cx);
        });

        let drawn = state.read(cx).stage.shown().cloned();
        let Some(shown) = drawn.filter(|_| frame.is_drawn()) else {
            state.read(cx).slot.hide();
            // Out of the owner's flow, so a closed popover adds no gap there.
            return div().absolute().into_any_element();
        };
        let (fade_in, outgoing) = state.update(cx, |state, _| state.stage.fades(now));
        if state.read(cx).stage.is_fading(now) {
            window.request_animation_frame();
        }

        let colors = cx.theme().colors;
        let body = |shown: &Shown, opacity: f32, window: &mut Window, cx: &mut App| {
            div()
                .id(ElementId::Name(shown.node.clone()))
                .p(space::XS)
                .opacity(opacity)
                .child((shown.content)(window, cx))
        };
        let content = body(&shown, frame.opacity * fade_in, window, cx);
        let content = if open {
            live(content, &state, &shown, self.on_close.clone(), window, cx)
        } else {
            content.into_any_element()
        };
        let outgoing = outgoing
            .map(|(old, alpha)| body(&old, frame.opacity * alpha, window, cx).into_any_element());
        let chrome = div()
            .size_full()
            .rounded(radius::CARD)
            .elevated(Elevation::Popover, &colors)
            .opacity(frame.opacity);
        let slot = state.read(cx).slot.clone();
        let surface = Surface::new(
            child_id(&self.id, "surface"),
            &slot,
            &shown.anchor,
            chrome,
            content,
        )
        .placement(shown.placement)
        .travel(overlay::travel(frame.offset))
        .live(open)
        .moved(state.read(cx).stage.moved())
        .outgoing(outgoing);
        Overlay::new(Layer::Popover, surface).into_any_element()
    }
}
