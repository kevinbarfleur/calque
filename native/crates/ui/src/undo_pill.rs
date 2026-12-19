//! The undo pill: a small dark notice that offers to take back what was just
//! done, such as "Chat deleted" with Undo, standing over the focused pane's
//! composer (PRM-53, PRM-54, MOT-32). The reference shows it only on its web
//! and phone builds; ours shows on every desktop build.
//!
//! # Anatomy
//!
//! A capsule at least 36 px high, edge included (38 with an action: its 28,
//! 4 above and below, and the edge), padded 14 before the message and after
//! it, or 4 after an action, its
//! parts 8 apart. It is dark in both schemes, as the reference's is: the
//! dark scheme's surface, its hairline edge and its popover shadow (the
//! reference: `rgba(18, 18, 20, 0.94)`, a white edge at 0.12 and `0 8px
//! 20px` at 0.36).
//!
//! - The message: 14 px at weight 600 in the dark scheme's text colour, on
//!   one line that ends in an ellipsis; it gives up its width before the
//!   actions do.
//! - Up to two actions: 13 px at weight 600, 28 px high, 12 px either side,
//!   on an opaque plate (the dark overlay under the plate wash, the
//!   reference's `#3a3a3f`), so nothing under the pill shows through. The
//!   plate deepens under the pointer and further while pressed; a focus ring
//!   in the dark scheme's colour shows for keyboard focus.
//! - No close button: the pill leaves when its dwell runs out, when an
//!   action is pressed, or when another pill replaces it.
//!
//! # Where it stands
//!
//! Centred over the composer the owner names ([`UndoPillHost::over`], the
//! focused pane's), its bottom 10 px above the composer's top, no wider than
//! the composer (PRM-54). Without a composer, centred 20 px above the
//! window's bottom edge, 16 px from either side at most.
//!
//! # Timing
//!
//! It stays [`DWELL`] (2.5 s), or the dwell its owner gives; none, or a zero
//! one, stays until it ends otherwise (PRM-53). One pill at a time: showing
//! another replaces it at once, without an exit, and the old one ends as
//! replaced. Its dwell holds while the pointer rests on it, while the
//! keyboard is on one of its actions, and while the window is in the
//! background, then resumes with what was left. The reference holds it only
//! while a finger rests on it; a pointer on its way to Undo must not see it
//! go.
//!
//! An action that ends the pill (the default) ends it first, then runs.
//!
//! # Motion
//!
//! It rises 16 px into place as it fades in over 220 ms, and leaves the same
//! way over 200 ms, accelerating away (MOT-32, [`Appearance::pill_toast`]).
//! The reference also grows it from 95 percent; our renderer cannot scale a
//! subtree, so it rises only. Under reduced motion it fades in place. While
//! it leaves it takes no input and has no node.
//!
//! # Automation
//!
//! - The pill: an alert `undo-pill` named by its message, since its offer
//!   expires and must be heard at once.
//! - Its actions: buttons `undo-pill.<action>`, the label in lower case with
//!   spaces as hyphens (`undo-pill.undo`), with hovered, pressed, focused
//!   and focus-visible.
//! - [`Pills`] emits a [`PillEvent`] when a pill shows, when an action is
//!   pressed, and when it ends, with the reason ([`PillEnd`]);
//!   [`Pills::state`] reads it with what is left of its dwell.
//!
//! # Use
//!
//! ```ignore
//! ui::undo_pill::show(
//!     UndoPill::new("Chat deleted")
//!         .undo(move |_, cx| restore(cx))
//!         .on_end(move |end, cx| if end != PillEnd::Action { commit(cx) }),
//!     cx,
//! );
//! ```

mod store;

pub use store::{PillEnd, PillEvent, PillState, Pills, dismiss, show};

use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::interaction::{Fill, Interaction, TrackInteraction as _, child_id, tracker};
use crate::motion::duration;
use crate::motion::{self, Appearance, presence};
use crate::overlay::{Anchor, Layer};
use crate::theme::{Colors, Elevation, over};
use crate::toast::layer::{Pinned, follow, give_back, holds, keyboard_in};
use crate::tokens::{self, ControlSize, radius, space, text, undo_pill as measure};
use gpui_kit::base::Button as Control;
use gpui_kit::base::motion::transition;
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, Div, ElementId, Entity, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce, SharedString,
    Stateful, Styled as _, Window, div, point,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// The pill's automation id, and the prefix of its actions'.
pub const PILL_NODE: &str = "undo-pill";

/// How long the pill stays: [`duration::PILL_DWELL`]. A dwell, not motion:
/// it holds under reduced motion.
pub const DWELL: Duration = duration::PILL_DWELL;

/// How many actions a pill carries (PRM-53).
pub const MAX_ACTIONS: usize = 2;

/// The pill's least height, its edge included (PRM-53: 36). With an action
/// it grows to the action's 28, 4 above and below and its edge: 38, as the
/// reference's does.
pub fn min_height() -> Pixels {
    measure::MIN_HEIGHT
}

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// One of the pill's actions.
#[derive(Clone)]
pub struct PillAction {
    pub(crate) label: SharedString,
    pub(crate) handler: Handler,
    /// Whether pressing it ends the pill (PRM-53: by default).
    pub(crate) dismisses: bool,
}

impl PillAction {
    pub fn new(
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            handler: Rc::new(handler),
            dismisses: true,
        }
    }

    /// Pressing it keeps the pill (PRM-53: `dismissOnPress`).
    pub fn keep_open(mut self) -> Self {
        self.dismisses = false;
        self
    }

    /// The action's automation id: the label in lower case, spaces as
    /// hyphens, under the pill's.
    pub fn node_id(&self) -> SharedString {
        let slug: String = self
            .label
            .trim()
            .to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join("-");
        format!("{PILL_NODE}.{slug}").into()
    }
}

type OnEnd = Rc<dyn Fn(PillEnd, &mut App)>;

/// What the pill says and offers. See the module documentation.
#[derive(Clone)]
pub struct UndoPill {
    pub(crate) message: SharedString,
    pub(crate) actions: Vec<PillAction>,
    pub(crate) dwell: Option<Duration>,
    pub(crate) on_end: Option<OnEnd>,
}

impl UndoPill {
    pub fn new(message: impl Into<SharedString>) -> Self {
        Self {
            message: message.into(),
            actions: Vec::new(),
            dwell: Some(DWELL),
            on_end: None,
        }
    }

    /// An "Undo" action that runs `handler`.
    pub fn undo(self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.action(PillAction::new("Undo", handler))
    }

    /// Adds an action, such as "Retry"; a pill carries [`MAX_ACTIONS`], and
    /// more are not shown.
    pub fn action(mut self, action: PillAction) -> Self {
        if self.actions.len() < MAX_ACTIONS {
            self.actions.push(action);
        }
        self
    }

    /// How long it stays, instead of [`DWELL`]: 6 s for a Done or a Snooze
    /// undo, for instance. A zero dwell never ends on its own.
    pub fn dwell(mut self, dwell: Duration) -> Self {
        self.dwell = Some(dwell);
        self
    }

    /// Stays until an action, another pill or the application ends it.
    pub fn sticky(mut self) -> Self {
        self.dwell = None;
        self
    }

    /// Called once when the pill ends, with why, after the store is updated.
    pub fn on_end(mut self, on_end: impl Fn(PillEnd, &mut App) + 'static) -> Self {
        self.on_end = Some(Rc::new(on_end));
        self
    }

    pub fn message(&self) -> &SharedString {
        &self.message
    }
}

/// Draws the application's undo pill. Mount one, in the main window's root
/// view, and name the focused pane's composer with [`UndoPillHost::over`];
/// it takes no room there.
#[derive(IntoElement)]
pub struct UndoPillHost {
    id: ElementId,
    composer: Option<Anchor>,
}

impl Default for UndoPillHost {
    fn default() -> Self {
        Self::new()
    }
}

impl UndoPillHost {
    pub fn new() -> Self {
        Self {
            id: ElementId::Name(PILL_NODE.into()),
            composer: None,
        }
    }

    /// Stands the pill over this composer, measured where it is drawn.
    pub fn over(mut self, composer: &Anchor) -> Self {
        self.composer = Some(composer.clone());
        self
    }
}

/// Where the pill goes for a window of `viewport`: centred over `composer`
/// and no wider, its bottom [`lift`] above it; or, without one, centred
/// [`floor`] above the window's bottom, 16 px from either side at most.
/// Returns the widest it may be and the point its bottom centre sits on.
pub fn stand(
    viewport: gpui_kit::Size<Pixels>,
    composer: Option<Bounds<Pixels>>,
) -> (Pixels, gpui_kit::Point<Pixels>) {
    match composer {
        Some(composer) => (
            composer.size.width,
            point(composer.center().x, composer.top() - measure::LIFT),
        ),
        None => (
            (viewport.width - space::XL * 2.).max(Pixels::ZERO),
            point(viewport.width / 2., viewport.height - measure::FLOOR),
        ),
    }
}

/// What the host keeps between frames.
struct HostState {
    /// What had the keyboard before it went to an action.
    previous_focus: Rc<RefCell<Option<FocusHandle>>>,
}

impl RenderOnce for UndoPillHost {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let store = Pills::global(cx);
        follow(&self.id, &store, window, cx);
        let previous_focus = window
            .use_keyed_state(child_id(&self.id, "host"), cx, |_, _| HostState {
                previous_focus: Rc::default(),
            })
            .read(cx)
            .previous_focus
            .clone();
        let Some((serial, pill, leaving)) = store
            .read(cx)
            .current()
            .map(|current| (current.serial, current.pill.clone(), current.is_leaving()))
        else {
            if store.read(cx).is_held() {
                store.update(cx, |pills, cx| pills.hold(false, cx));
            }
            return div().absolute().into_any_element();
        };
        let live = !leaving;
        // Keyed by the pill shown, so a replacement enters afresh.
        let frame = presence(
            child_id(&self.id, SharedString::from(format!("pill-{serial}"))),
            live,
            &Appearance::pill_toast(),
            window,
            cx,
        );

        let ids: Vec<SharedString> = if live {
            pill.actions.iter().map(PillAction::node_id).collect()
        } else {
            Vec::new()
        };
        let keyboard = keyboard_in(&ids, window);
        if !keyboard {
            *previous_focus.borrow_mut() = window.focused(cx);
        }
        let pointer = tracker(&self.id, window, cx);
        let hovered = live && pointer.read(cx).hovered;
        let held = holds(hovered, keyboard, window);
        if store.read(cx).is_held() != held {
            store.update(cx, |pills, cx| pills.hold(held, cx));
        }
        if !frame.is_drawn() {
            return div().absolute().into_any_element();
        }

        let composer = self.composer.clone();
        let (widest, _) = stand(
            window.viewport_size(),
            composer.as_ref().and_then(Anchor::bounds),
        );
        let actions: Vec<AnyElement> = pill
            .actions
            .iter()
            .map(|action| {
                if live {
                    let press = press(action, &store, &ids, &previous_focus);
                    pill_action(action.node_id(), action.label.clone(), press, window, cx)
                } else {
                    action_plate(action.label.clone(), &Colors::dark()).into_any_element()
                }
            })
            .collect();
        let body = capsule(&pill.message, !actions.is_empty(), widest)
            .opacity(frame.opacity)
            .children(actions);
        let body = if live {
            live_pill(body, &pill.message, &pointer, hovered)
        } else {
            body.into_any_element()
        };
        let rise = frame.offset.y;
        Pinned::new(Layer::Toast, body, move |viewport, size| {
            let (_, foot) = stand(viewport, composer.as_ref().and_then(Anchor::bounds));
            point(foot.x - size.width / 2., foot.y - size.height + rise)
        })
        .into_any_element()
    }
}

/// What pressing `action` does: end the pill first unless the action keeps
/// it (PRM-53), run the action, and give the keyboard back when it had gone
/// to the pill.
fn press(
    action: &PillAction,
    store: &Entity<Pills>,
    ids: &[SharedString],
    previous_focus: &Rc<RefCell<Option<FocusHandle>>>,
) -> Click {
    let (action, store, ids, previous_focus) = (
        action.clone(),
        store.clone(),
        ids.to_vec(),
        previous_focus.clone(),
    );
    Rc::new(move |_, window, cx| {
        store.update(cx, |pills, cx| {
            pills.acted(action.label.clone(), cx);
            if action.dismisses {
                pills.dismiss(PillEnd::Action, cx);
            }
        });
        if action.dismisses {
            let previous = previous_focus.borrow().clone();
            give_back(&ids, previous.as_ref(), window, cx);
        }
        (action.handler)(window, cx);
    })
}

/// The capsule and its message, in the dark scheme's colours.
fn capsule(message: &SharedString, has_actions: bool, widest: Pixels) -> Stateful<Div> {
    let dark = Colors::dark();
    div()
        .id(PILL_NODE)
        .flex()
        .items_center()
        .gap(space::MD)
        .min_h(min_height())
        .max_w(widest)
        .py(space::XS)
        .pl(measure::PADDING_X)
        .pr(if has_actions {
            space::XS
        } else {
            measure::PADDING_X
        })
        .rounded(radius::PILL)
        .bg(dark.surface)
        .border_1()
        .border_color(dark.hairline())
        .shadow(dark.shadow(Elevation::Popover))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(text::LEAD.0)
                .line_height(text::LEAD.1)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(dark.text)
                .child(message.clone()),
        )
}

/// A showing pill takes the pointer, which holds its dwell, and declares its
/// node.
fn live_pill(
    body: Stateful<Div>,
    message: &SharedString,
    pointer: &Entity<Interaction>,
    hovered: bool,
) -> AnyElement {
    body.occlude()
        .track_interaction(pointer)
        .automation(Node::new(PILL_NODE, Role::Alert, message.clone()).hovered(hovered))
        .into_any_element()
}

/// An action's plate: the dark overlay under the plate wash `alpha`.
fn plate_color(alpha: f32, dark: &Colors) -> Hsla {
    over(dark.wash(alpha), dark.overlay)
}

/// The fill an action moves between: the reference's resting plate, then
/// the ladder's next steps under the pointer and while pressed.
fn action_fill(dark: &Colors) -> Fill {
    Fill {
        rest: dark.state.plate_hover,
        hover: dark.state.plate_pressed,
        pressed: dark.state.track_hover,
    }
}

/// An action at rest, for a pill that leaves.
fn action_plate(label: SharedString, dark: &Colors) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .h(ControlSize::Medium.height())
        .px(space::LG)
        .rounded(radius::PILL)
        .bg(plate_color(action_fill(dark).rest, dark))
        .text_size(text::BODY.0)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(dark.text)
        .child(label)
}

/// One of the pill's actions.
fn pill_action(
    id: SharedString,
    label: SharedString,
    press: Click,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let dark = Colors::dark();
    let element = ElementId::Name(id.clone());
    let state = tracker(&element, window, cx);
    let interaction = *state.read(cx);
    let alpha = action_fill(&dark).sample(&element, interaction, true, window, cx);
    let focus_handle = focus::handle(&element, window, cx);
    let ring_visible = focus::is_visible(&focus_handle, window);
    let node = Node::new(id, Role::Button, label.clone())
        .hovered(interaction.hovered)
        .pressed(interaction.is_pressed())
        .focus(&focus_handle, window);
    Control::new(element.clone())
        .relative()
        .flex_none()
        .h(ControlSize::Medium.height())
        .px(space::LG)
        .rounded(radius::PILL)
        .bg(plate_color(alpha, &dark))
        .text_size(text::BODY.0)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(dark.text)
        .track_focus(&focus_handle)
        .cursor_pointer()
        .track_interaction(&state)
        .on_click(move |event, window, cx| press(event, window, cx))
        .child(label)
        .child(ring(&element, ring_visible, window, cx))
        .automation(node)
        .into_any_element()
}

/// The focus ring of an action, in the dark scheme's ring colour whatever
/// the scheme, so it reads on the dark pill (see [`crate::focus`]).
fn ring(
    id: &ElementId,
    visible: bool,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let opacity = transition(
        (id.clone(), "focus-ring"),
        if visible { 1. } else { 0. },
        motion::focus(),
        window,
        cx,
    );
    let color = Colors::dark().focus_ring;
    let width = tokens::FOCUS_RING;
    div()
        .absolute()
        .top(-width)
        .bottom(-width)
        .left(-width)
        .right(-width)
        .rounded(radius::PILL)
        .border(width)
        .border_color(Hsla {
            a: color.a * opacity,
            ..color
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{Rgba, px, size};

    #[test]
    fn the_pill_takes_the_reference_measures() {
        assert_eq!(min_height(), px(36.));
        assert_eq!(measure::PADDING_X, px(14.));
        assert_eq!(measure::LIFT, px(10.));
        assert_eq!(measure::FLOOR, px(20.));
        assert_eq!(ControlSize::Medium.height(), px(28.), "an action");
        assert_eq!(space::LG, px(12.), "an action's sides");
        assert_eq!((text::LEAD.0, text::BODY.0), (px(14.), px(13.)));
    }

    #[test]
    fn it_stands_over_the_composer_or_above_the_window_bottom() {
        let window = size(px(1200.), px(800.));
        let composer = Bounds::new(point(px(300.), px(640.)), size(px(600.), px(90.)));
        let (widest, foot) = stand(window, Some(composer));
        assert_eq!(widest, px(600.), "no wider than the composer");
        assert_eq!(foot, point(px(600.), px(630.)));
        let (widest, foot) = stand(window, None);
        assert_eq!(widest, px(1168.));
        assert_eq!(foot, point(px(600.), px(780.)));
    }

    #[test]
    fn an_action_is_named_from_its_label() {
        let undo = PillAction::new("Undo", |_, _| {});
        assert_eq!(undo.node_id(), "undo-pill.undo");
        assert_eq!(
            PillAction::new(" Open  chat ", |_, _| {}).node_id(),
            "undo-pill.open-chat"
        );
        assert!(undo.dismisses);
        assert!(!undo.keep_open().dismisses);
    }

    #[test]
    fn a_pill_carries_two_actions_at_most() {
        let pill = UndoPill::new("Answer not sent")
            .action(PillAction::new("Retry", |_, _| {}))
            .undo(|_, _| {})
            .action(PillAction::new("Open", |_, _| {}));
        let labels: Vec<&str> = pill
            .actions
            .iter()
            .map(|action| action.label.as_ref())
            .collect();
        assert_eq!(labels, ["Retry", "Undo"]);
        assert_eq!(pill.dwell, Some(DWELL));
        assert_eq!(UndoPill::new("Sticky").sticky().dwell, None);
    }

    #[test]
    fn the_action_plate_is_the_reference_grey_and_deepens() {
        let dark = Colors::dark();
        let fill = action_fill(&dark);
        let rest = Rgba::from(plate_color(fill.rest, &dark));
        // The reference's #3a3a3f, within one level of 8-bit colour.
        for (channel, reference) in [(rest.r, 0x3a), (rest.g, 0x3a), (rest.b, 0x3f)] {
            assert!((channel * 255. - reference as f32).abs() <= 1.5, "{rest:?}");
        }
        assert!(fill.rest < fill.hover && fill.hover < fill.pressed);
    }
}
