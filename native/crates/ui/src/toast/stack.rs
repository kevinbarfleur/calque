//! The stack that draws the application's toasts at the window's top right.

use super::Toast;
use super::card::{CardMotion, Click, Controls, card, control_ids, node_id};
use super::layer::{Pinned, follow, give_back, holds, keyboard_in};
use super::queue::Place;
use super::store::{ToastEnd, Toasts};
use crate::automation::{Automation as _, Node, Role};
use crate::interaction::{Interaction, TrackInteraction as _, child_id, tracker};
use crate::motion::{self, Appearance};
use crate::overlay::Layer;
use crate::tokens::toast as measure;
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, Stateful, Styled as _, Window, canvas,
    div, point, px,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// The automation id of the stack.
pub const STACK_NODE: &str = "toasts";

/// The stack's width: the reference's 360 px viewport (PRM-51).
pub fn width() -> Pixels {
    measure::WIDTH
}

/// Draws the application's toasts. Mount one, in the main window's root
/// view; it takes no room there. See the [module](super) documentation.
#[derive(IntoElement)]
pub struct ToastStack {
    id: ElementId,
    below: Pixels,
}

impl Default for ToastStack {
    fn default() -> Self {
        Self::new()
    }
}

impl ToastStack {
    pub fn new() -> Self {
        Self {
            id: ElementId::Name(STACK_NODE.into()),
            below: px(0.),
        }
    }

    /// Starts the stack under a band across the top of the window, such as
    /// a title bar `height` high, so no toast covers the window's buttons.
    pub fn below(mut self, height: Pixels) -> Self {
        self.below = height;
        self
    }
}

/// Gives the keyboard back once a card it was in ends.
type GiveBack = Rc<dyn Fn(&mut Window, &mut App)>;

/// What the stack keeps between frames.
struct StackState {
    /// Each card's height, measured as it was last drawn.
    heights: Rc<RefCell<HashMap<SharedString, Pixels>>>,
    /// What had the keyboard before it went into a card, to give it back
    /// when that card ends.
    previous_focus: Rc<RefCell<Option<FocusHandle>>>,
}

/// A live card's wrapper takes the pointer, which holds the stack, and
/// declares the card's node.
fn live(
    wrapper: Stateful<Div>,
    key: &str,
    toast: &Toast,
    pointer: &Entity<Interaction>,
    hovered: bool,
) -> AnyElement {
    let mut node = Node::new(node_id(key), toast.kind.role(), toast.title.clone())
        .value(toast.kind.as_str())
        .hovered(hovered);
    if let Some(details) = toast.details() {
        node = node.description(details);
    }
    wrapper
        .occlude()
        .track_interaction(pointer)
        .automation(node)
        .into_any_element()
}

/// What the controls of a live card do: end the toast for the right reason,
/// run its handlers, and give the keyboard back when it had gone into it.
fn controls(
    key: &SharedString,
    toast: &Toast,
    store: &Entity<Toasts>,
    give_back: &GiveBack,
) -> Controls {
    let end = |reason: ToastEnd| {
        let (key, store, give_back) = (key.clone(), store.clone(), give_back.clone());
        move |window: &mut Window, cx: &mut App| {
            store.update(cx, |toasts, cx| toasts.dismiss(&key, reason, cx));
            give_back(window, cx);
        }
    };
    let close = end(ToastEnd::Closed);
    let action = toast.action.clone().map(|action| -> Click {
        let (key, store) = (key.clone(), store.clone());
        let finish = end(ToastEnd::Action);
        // PRM-50: the handler runs, then the toast ends.
        Rc::new(move |_, window, cx| {
            store.update(cx, |toasts, cx| toasts.acted(&key, cx));
            (action.handler)(window, cx);
            if action.dismisses {
                finish(window, cx);
            }
        })
    });
    let body = toast.on_press.clone().map(|handler| -> Click {
        let finish = end(ToastEnd::Pressed);
        Rc::new(move |_, window, cx| {
            handler(window, cx);
            finish(window, cx);
        })
    });
    Controls {
        close: Rc::new(move |_, window, cx| close(window, cx)),
        action,
        body,
    }
}

impl RenderOnce for ToastStack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let store = Toasts::global(cx);
        follow(&self.id, &store, window, cx);
        let state = window.use_keyed_state(child_id(&self.id, "stack"), cx, |_, _| StackState {
            heights: Rc::default(),
            previous_focus: Rc::default(),
        });
        let (heights, previous_focus) = {
            let state = state.read(cx);
            (state.heights.clone(), state.previous_focus.clone())
        };
        let drawn = store.read(cx).drawn();
        let now = cx.background_executor().now();
        let reduced = motion::reduced(cx);
        let appearance = Appearance::toast();

        // The keyboard in a live card holds the stack; what had it before is
        // kept to give it back.
        let ids: Vec<SharedString> = drawn
            .iter()
            .filter(|(_, _, place)| *place == Place::Shown)
            .flat_map(|(key, toast, _)| control_ids(key, toast))
            .collect();
        let keyboard = keyboard_in(&ids, window);
        if !keyboard {
            *previous_focus.borrow_mut() = window.focused(cx);
        }
        let give_back: GiveBack = {
            let previous_focus = previous_focus.clone();
            Rc::new(move |window, cx| {
                let previous = previous_focus.borrow().clone();
                give_back(&ids, previous.as_ref(), window, cx)
            })
        };

        let mut cards = Vec::new();
        let mut top = px(0.);
        let mut hovered = false;
        let mut moving = false;
        let mut measured = Vec::new();
        for (key, toast, place) in drawn {
            let id = ElementId::Name(node_id(&key));
            let frame = window
                .use_keyed_state(child_id(&id, "motion"), cx, |_, _| CardMotion::absent(now))
                .update(cx, |motion, _| {
                    motion.update(place == Place::Shown, &appearance, reduced, now)
                });
            moving |= frame.moving;
            if !frame.drawn {
                continue;
            }
            measured.push(key.clone());
            let height = heights.borrow().get(&key).copied().unwrap_or_default();
            let y = motion::spring((id.clone(), "y"), top, motion::glide(), window, cx);
            if height > px(0.) {
                top += height + measure::STACK_GAP;
            }
            let shown = place == Place::Shown;
            let pointer = tracker(&id, window, cx);
            let card_hovered = shown && pointer.read(cx).hovered;
            hovered |= card_hovered;
            let controls = shown.then(|| controls(&key, &toast, &store, &give_back));
            let measure = {
                let (heights, key) = (heights.clone(), key.clone());
                canvas(
                    move |bounds, window, _| {
                        let mut heights = heights.borrow_mut();
                        if heights.get(&key) != Some(&bounds.size.height) {
                            heights.insert(key.clone(), bounds.size.height);
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full()
            };
            let wrapper = div()
                .id(id)
                .absolute()
                .top(y)
                .left(frame.offset.x)
                .w(width())
                .opacity(frame.opacity)
                .child(card(&key, &toast, controls, window, cx))
                .child(measure);
            cards.push(if shown {
                live(wrapper, &key, &toast, &pointer, card_hovered)
            } else {
                wrapper.into_any_element()
            });
        }
        heights.borrow_mut().retain(|key, _| measured.contains(key));
        if moving {
            window.request_animation_frame();
        }
        let held = holds(hovered, keyboard, window);
        if store.read(cx).is_held() != held {
            store.update(cx, |toasts, cx| toasts.hold(held, cx));
        }
        if cards.is_empty() {
            // Out of the owner's flow, so an empty stack adds no gap there.
            return div().absolute().into_any_element();
        }

        let column = div()
            .relative()
            .w(width())
            .h((top - measure::STACK_GAP).max(px(0.)))
            .children(cards)
            .automation(Node::new(STACK_NODE, Role::Region, "Notifications"));
        let (inset_top, inset_end) = (self.below + measure::INSET, measure::INSET);
        Pinned::new(Layer::Toast, column, move |viewport, size| {
            point(viewport.width - inset_end - size.width, inset_top)
        })
        .into_any_element()
    }
}
