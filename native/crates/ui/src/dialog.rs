//! A modal dialog: the window dims and a card in its middle asks for an
//! answer (PRM-33, PRM-34, PRM-35, PRM-38, MOT-27, MOT-28). Alerts and
//! prompts are dialogs too ([`crate::alert`]).
//!
//! # Anatomy
//!
//! - Scrim: the whole window under the theme's scrim, taking every press.
//! - Card: centred in the window, 440 px wide (alerts 400), never closer
//!   than 16 px to the window's sides nor 24 px to its top and bottom; the
//!   dialog radius, the dialog elevation (overlay fill, hairline, two-layer
//!   shadow), 13/18 text.
//! - Header: 18 px above, 14 below, 20 on the leading side and 56 on the
//!   trailing one, clear of the close button (20 without it). The title row
//!   (an optional leading glyph 10 px before the title, at least 24 high):
//!   the title at 17/24, semibold, one line ending in an ellipsis. Under it,
//!   4 px apart, the optional subtitle at 13/18 in the secondary text colour,
//!   wrapping.
//! - Body (optional): the owner's content in a column with 14 px gaps, 2 px
//!   under the header, 20 px from the sides and the bottom. It scrolls when
//!   the card reaches its tallest, the header and footer staying in place,
//!   and each edge fades over up to 20 px where there is more to show
//!   (PRM-34).
//! - Footer (optional): a row, 8 px gaps, 4 px above (12 over a hairline
//!   after a body), 20 on the sides, 16 below: the leading action, a
//!   flexible gap, the secondary action, the primary action (PRM-35). Each
//!   is a large button at least 80 px wide. A destructive action takes the
//!   destructive look wherever it sits; otherwise the primary is the primary
//!   button and the others are plain.
//! - Close button: the 28 px round ghost button with a 15 px cross, 15 px
//!   from the top and trailing edges, drawn last so the keyboard reaches it
//!   last. An alert has none.
//!
//! # States
//!
//! - Open, then leaving: while it leaves it keeps what it showed, its card
//!   takes no input, its scrim lets presses through to the window, and it
//!   has no automation node. The reference's scrim keeps blocking the window
//!   for the 220 ms of its exit; ours gives the window back at once.
//! - Not dismissable: Escape and a press on the scrim are refused (see
//!   Dismissal); the close button is still honoured.
//! - Refused: the card shakes sideways once (MOT-28); under reduced motion
//!   its edge flashes the danger colour instead. The owner raises its own
//!   refusals, such as a value it cannot accept, with [`Dialog::refusal`].
//! - The actions carry their own states: disabled, busy (see
//!   [`crate::button`]).
//!
//! # Keys and focus
//!
//! Opening takes the keyboard to the dialog's first stop: the body's first
//! field or button, else the footer's first action in its order, else the
//! close button. Tab and Shift+Tab go round the dialog's stops and never
//! leave it (the toolkit's focus trap, driven by the window root). Closing
//! gives the keyboard back to the trigger, found by its automation id, or to
//! what had it before the dialog opened. While the dialog is open and
//! nothing has the keyboard, the dialog takes it back.
//!
//! # Dismissal
//!
//! Escape, from anywhere in the dialog (a field without a cancel handler lets
//! it through), and a press on the scrim ask the owner to close the dialog
//! with their [`Dismissal`], when it is dismissable (the default). When it is
//! not, both are refused: the card shakes and nothing closes.
//!
//! # Motion
//!
//! The scrim fades in and out over 220 ms ease-out. The card fades over
//! 200 ms ease-out while it rises 6 px into place over 220 ms on the
//! dialog curve, and does the reverse as it leaves (MOT-27); the reference
//! also scales it from 0.965, which our renderer cannot do to a subtree. A
//! refusal shakes it over 360 ms (MOT-28). Under reduced motion the fades
//! keep their timing, the card does not rise, and a refusal flashes its edge.
//!
//! # Automation
//!
//! The card is the node `<id>`, role dialog or, for an alert, alert dialog,
//! named by its title, described by its subtitle and modal; the platform's
//! accessibility tree gets the same role, title, subtitle and modal flag.
//! Inside it: `<id>.title` (heading), `<id>.subtitle` (text), `<id>.body`
//! (region), `<id>.action.<key>` for each action, `<id>.close`; the scrim is
//! `<id>.scrim`. The owner's content declares its own nodes.
//!
//! # Use
//!
//! The owner says on every frame whether the dialog is open, renders it with
//! `open(false)` once it closes so it can leave, and closes it from
//! [`Dialog::on_close`] and from its actions' handlers.

mod layout;
#[cfg(test)]
mod tests;

pub use layout::Place;
pub use measure::{ALERT_WIDTH, BODY_GAP, LIST_GAP, WIDTH};

use crate::automation::{Automation as _, Node, Role};
use crate::button::Button;
use crate::icon::{Face, Glyph, IconButton, IconButtonVariant, Symbol};
use crate::interaction::child_id;
use crate::motion::{Appearance, presence};
use crate::overlay::stage::{Change, give_back};
use crate::overlay::{Align, Anchor, Layer, Overlay, Placement, Side, Slot, Surface};
use crate::refusal::{self, Refusal};
use crate::theme::{ActiveTheme as _, Colors, Elevate as _, Elevation, mix};
use crate::tokens::{ControlSize, dialog as measure, radius, space, stroke, text};
use gpui_kit::base::FocusTrapElement as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, FocusHandle, FontWeight, Global,
    InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ParentElement as _, Pixels,
    RenderOnce, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    Window, accesskit, actions, anchored, deferred, div, linear_color_stop, linear_gradient, point,
    px,
};
use std::rc::Rc;

/// The key context of an open dialog.
pub const CONTEXT: &str = "OverlayDialog";

actions!(overlay_dialog, [Cancel]);

/// Marks an application whose dialog keys are bound.
struct KeysBound;

impl Global for KeysBound {}

/// Binds Escape for dialogs, once per application. A dialog binds it as it
/// draws, so an application, a test or the gallery needs no setup.
pub fn bind_keys(cx: &mut App) {
    if cx.has_global::<KeysBound>() {
        return;
    }
    cx.set_global(KeysBound);
    cx.bind_keys([KeyBinding::new("escape", Cancel, Some(CONTEXT))]);
}

/// Why a dialog asks its owner to close it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dismissal {
    Escape,
    /// A press on the dimmed window around the card.
    Backdrop,
    CloseButton,
}

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type OnClose = Rc<dyn Fn(&Dismissal, &mut Window, &mut App)>;
/// What a dismissal does on this frame: ask the owner, or refuse.
type Dismiss = Rc<dyn Fn(Dismissal, &mut Window, &mut App)>;

/// Builds a dialog's body on each frame.
pub type Content = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// One action of a dialog's footer.
#[derive(Clone)]
pub struct DialogAction {
    key: SharedString,
    label: SharedString,
    destructive: bool,
    disabled: bool,
    busy: bool,
    command: Option<SharedString>,
    handler: Option<Handler>,
}

impl DialogAction {
    /// `key` names the action among the dialog's, so its button is
    /// `<dialog>.action.<key>`; `label` is drawn and names it.
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            destructive: false,
            disabled: false,
            busy: false,
            command: None,
            handler: None,
        }
    }

    /// An action that deletes or ends something.
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The action runs: its button takes no click and shows a loader.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// The id of the command the action runs, from the command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn on_press(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.handler = Some(Rc::new(handler));
        self
    }

    pub fn key(&self) -> &SharedString {
        &self.key
    }

    pub fn label(&self) -> &SharedString {
        &self.label
    }

    pub fn is_destructive(&self) -> bool {
        self.destructive
    }
}

/// What a dialog shows, kept while it leaves.
#[derive(Clone)]
struct Shown {
    key: SharedString,
    alert: bool,
    title: SharedString,
    subtitle: Option<SharedString>,
    icon: Option<Face>,
    body: Option<Content>,
    /// In the footer's order ([`Place::ORDER`]).
    actions: [Option<DialogAction>; 3],
    close_label: SharedString,
    width: Pixels,
    trigger: Option<SharedString>,
}

impl Shown {
    fn close_button(&self) -> bool {
        !self.alert
    }
}

#[derive(IntoElement)]
pub struct Dialog {
    id: SharedString,
    open: bool,
    key: Option<SharedString>,
    alert: bool,
    title: SharedString,
    subtitle: Option<SharedString>,
    icon: Option<Face>,
    body: Option<Content>,
    actions: [Option<DialogAction>; 3],
    dismissable: bool,
    close_label: SharedString,
    width: Option<Pixels>,
    trigger: Option<SharedString>,
    refusal: Refusal,
    on_close: Option<OnClose>,
}

impl Dialog {
    /// `id` is the dialog's automation id, a dotted path derived from data,
    /// and names its state among its owner's elements. `title` is drawn and
    /// names the dialog.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            open: false,
            key: None,
            alert: false,
            title: title.into(),
            subtitle: None,
            icon: None,
            body: None,
            actions: [None, None, None],
            dismissable: true,
            close_label: "Close".into(),
            width: None,
            trigger: None,
            refusal: Refusal::default(),
            on_close: None,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Names what the dialog shows. A dialog that stays open with another
    /// key, such as the next alert of a queue, shows the new content at once
    /// and gives the keyboard to its first stop. By default, the dialog's id.
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// An alert: 400 px wide, without a close button, and an alert dialog for
    /// the platform's accessibility tree (PRM-40).
    pub fn alert(mut self) -> Self {
        self.alert = true;
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// A glyph before the title.
    pub fn icon(mut self, face: impl Into<Face>) -> Self {
        self.icon = Some(face.into());
        self
    }

    /// The body, built on each frame, also while the dialog leaves.
    pub fn body(mut self, content: impl Fn(&mut Window, &mut App) -> AnyElement + 'static) -> Self {
        self.body = Some(Rc::new(content));
        self
    }

    /// The action on the footer's leading edge.
    pub fn leading(mut self, action: DialogAction) -> Self {
        self.actions[0] = Some(action);
        self
    }

    /// The action before the primary one, usually Cancel.
    pub fn secondary(mut self, action: DialogAction) -> Self {
        self.actions[1] = Some(action);
        self
    }

    /// The action the dialog is about, on the trailing edge.
    pub fn primary(mut self, action: DialogAction) -> Self {
        self.actions[2] = Some(action);
        self
    }

    /// Whether Escape and a press on the scrim close the dialog. A dialog
    /// that must be answered refuses them instead. True by default.
    pub fn dismissable(mut self, dismissable: bool) -> Self {
        self.dismissable = dismissable;
        self
    }

    /// The close button's name. "Close" by default.
    pub fn close_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_label = label.into();
        self
    }

    /// Another width for the card than the dialog's or the alert's.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// The automation id of the control that opened the dialog: it gets the
    /// keyboard back when the dialog closes.
    pub fn trigger(mut self, id: impl Into<SharedString>) -> Self {
        self.trigger = Some(id.into());
        self
    }

    /// The owner's refusals, such as a value it cannot accept: each new one
    /// shakes the card once.
    pub fn refusal(mut self, refusal: Refusal) -> Self {
        self.refusal = refusal;
        self
    }

    /// Asked to close: Escape or a press on the scrim while the dialog is
    /// dismissable, or the close button.
    pub fn on_close(mut self, close: impl Fn(&Dismissal, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(close));
        self
    }

    fn wanted(&mut self) -> Option<Shown> {
        if !self.open {
            return None;
        }
        let width = self.width.unwrap_or(if self.alert {
            measure::ALERT_WIDTH
        } else {
            measure::WIDTH
        });
        Some(Shown {
            key: self.key.take().unwrap_or_else(|| self.id.clone()),
            alert: self.alert,
            title: self.title.clone(),
            subtitle: self.subtitle.take(),
            icon: self.icon.take(),
            body: self.body.take(),
            actions: std::mem::take(&mut self.actions),
            close_label: self.close_label.clone(),
            width,
            trigger: self.trigger.take(),
        })
    }
}

struct DialogState {
    /// Held by the card while the dialog is open; its focus trap.
    container: FocusHandle,
    open: bool,
    shown: Option<Shown>,
    /// What had the keyboard before the dialog opened.
    previous_focus: Option<FocusHandle>,
    /// The keyboard goes to the dialog's first stop once the card is drawn.
    place_focus: bool,
    /// The dialog's own refusals: Escape or a press on the scrim refused.
    refused: Refusal,
    slot: Slot,
    anchor: Anchor,
    scroll: ScrollHandle,
}

impl DialogState {
    fn sync(&mut self, wanted: Option<Shown>) -> Change {
        let change = layout::change(
            self.open,
            self.shown.as_ref().map(|shown| shown.key.as_ref()),
            wanted.as_ref().map(|shown| shown.key.as_ref()),
        );
        self.open = wanted.is_some();
        if let Some(wanted) = wanted {
            self.shown = Some(wanted);
        }
        if matches!(change, Change::Opened | Change::Switched) {
            self.slot.opened();
            self.place_focus = true;
            self.scroll.set_offset(point(px(0.), px(0.)));
        }
        change
    }
}

/// Moves the keyboard for this frame's `change`; focus moves after the
/// frame, once the card is drawn.
fn follow_focus(state: &Entity<DialogState>, change: Change, window: &mut Window, cx: &mut App) {
    let container = state.read(cx).container.clone();
    let focused = window.focused(cx);
    match change {
        Change::Opened => {
            state.update(cx, |state, _| state.previous_focus = focused);
            take(&container, window, cx);
        }
        Change::Switched => take(&container, window, cx),
        Change::Closed => {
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
        }
        Change::Same => {
            if !state.read(cx).open {
                return;
            }
            if focused.is_none() {
                state.update(cx, |state, _| state.place_focus = true);
                take(&container, window, cx);
            } else if state.read(cx).place_focus {
                if container.is_focused(window) {
                    state.update(cx, |state, _| state.place_focus = false);
                    window.defer(cx, move |window, cx| first_stop(&container, window, cx));
                } else if container.contains_focused(window, cx) {
                    // Something inside took it first, such as the person.
                    state.update(cx, |state, _| state.place_focus = false);
                } else {
                    // Something outside took it in the same moment: a menu
                    // that closed as the dialog opened.
                    take(&container, window, cx);
                }
            }
        }
    }
}

/// Gives the card the keyboard after this frame.
fn take(container: &FocusHandle, window: &mut Window, cx: &mut App) {
    let container = container.clone();
    window.defer(cx, move |window, cx| window.focus(&container, cx));
}

/// Moves the keyboard from the card to its first stop, in the window's tab
/// order, where the card's stops follow the card itself. A card without a
/// stop keeps it.
fn first_stop(container: &FocusHandle, window: &mut Window, cx: &mut App) {
    window.focus_next(cx);
    if !container.contains_focused(window, cx) {
        window.focus(container, cx);
    }
}

/// Records `node` for an element only while the dialog is open.
fn named<E: IntoElement>(element: E, node: Node, live: bool) -> AnyElement {
    if live {
        element.automation(node).into_any_element()
    } else {
        element.into_any_element()
    }
}

/// A fade from the card's fill to clear, over one edge of the body.
fn fade(top: bool, height: Pixels, colors: &Colors) -> Div {
    let fill = colors.elevated_fill(Elevation::Dialog);
    let mut clear = fill;
    clear.a = 0.;
    let toward_the_middle = if top { 180. } else { 0. };
    div()
        .absolute()
        .left_0()
        .right_0()
        .h(height)
        .map(|edge| if top { edge.top_0() } else { edge.bottom_0() })
        .bg(linear_gradient(
            toward_the_middle,
            linear_color_stop(fill, 0.),
            linear_color_stop(clear, 1.),
        ))
}

/// What one frame of a dialog draws with.
struct Draw {
    id: SharedString,
    element: ElementId,
    shown: Shown,
    live: bool,
    colors: Colors,
    dismiss: Dismiss,
    container: FocusHandle,
    scroll: ScrollHandle,
}

impl Draw {
    fn header(&self) -> AnyElement {
        let colors = &self.colors;
        let shown = &self.shown;
        let (size, line) = text::HEADLINE;
        let title = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(size)
            .line_height(line)
            // The reference's 650; the bundled face stops at semibold.
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors.text)
            .child(shown.title.clone());
        let title = named(
            title,
            Node::new(
                format!("{}.title", self.id),
                Role::Heading,
                shown.title.clone(),
            ),
            self.live,
        );
        let subtitle = shown.subtitle.clone().map(|subtitle| {
            let element = div()
                .text_size(text::BODY.0)
                .line_height(text::BODY.1)
                .text_color(colors.text_secondary)
                .child(subtitle.clone());
            named(
                element,
                Node::new(format!("{}.subtitle", self.id), Role::Text, subtitle),
                self.live,
            )
        });
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(space::XS)
            .pt(measure::HEADER_TOP)
            .pb(measure::HEADER_BOTTOM)
            .pl(measure::INSET)
            .pr(layout::header_trailing(shown.close_button()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(measure::TITLE_GAP)
                    .min_h(line)
                    .when_some(shown.icon, |row, face| {
                        row.child(Glyph::STATUS.face(face, colors.text_secondary))
                    })
                    .child(title),
            )
            .children(subtitle)
            .into_any_element()
    }

    fn body(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let content = self.shown.body.clone()?;
        let scroll = &self.scroll;
        let (above, below) = layout::fades(scroll.offset().y, scroll.max_offset().y);
        let colors = self.colors;
        let body = div()
            .id(child_id(&self.element, "body"))
            .flex_auto()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(scroll)
            .pt(space::HAIR)
            .px(measure::INSET)
            .pb(measure::INSET)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(measure::BODY_GAP)
                    .child(content(window, cx)),
            );
        let body = named(
            body,
            Node::new(
                format!("{}.body", self.id),
                Role::Region,
                self.shown.title.clone(),
            ),
            self.live,
        );
        Some(
            div()
                .relative()
                .flex()
                .flex_col()
                .flex_auto()
                .min_h_0()
                .child(body)
                .when(above > px(0.), |frame| {
                    frame.child(fade(true, above, &colors))
                })
                .when(below > px(0.), |frame| {
                    frame.child(fade(false, below, &colors))
                })
                .into_any_element(),
        )
    }

    fn action(&self, place: Place, action: &DialogAction) -> AnyElement {
        let handler = action.handler.clone();
        let live = self.live;
        let mut button = Button::new(
            format!("{}.action.{}", self.id, action.key),
            action.label.clone(),
        )
        .variant(layout::variant(place, action.destructive))
        .size(ControlSize::Large)
        .disabled(action.disabled)
        .busy(action.busy)
        .on_click(move |_, window, cx| {
            if let Some(handler) = handler.as_ref().filter(|_| live) {
                handler(window, cx);
            }
        });
        if let Some(command) = &action.command {
            button = button.command(command.clone());
        }
        // A column stretches the button to the least width, its label centred.
        div()
            .flex_none()
            .flex()
            .flex_col()
            .min_w(measure::BUTTON_MIN_WIDTH)
            .child(button)
            .into_any_element()
    }

    fn footer(&self, after_body: bool) -> Option<AnyElement> {
        let actions = &self.shown.actions;
        if actions.iter().all(Option::is_none) {
            return None;
        }
        let at = |index: usize| -> Option<AnyElement> {
            actions[index]
                .as_ref()
                .map(|action| self.action(Place::ORDER[index], action))
        };
        Some(
            div()
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .gap(space::MD)
                .pt(layout::footer_top(after_body))
                .px(measure::INSET)
                .pb(space::XL)
                .when(after_body, |footer| {
                    footer
                        .border_t(stroke::HAIRLINE)
                        .border_color(self.colors.hairline())
                })
                .children(at(0))
                .child(div().flex_1())
                .children(at(1))
                .children(at(2))
                .into_any_element(),
        )
    }

    fn close_button(&self) -> Option<AnyElement> {
        if !self.shown.close_button() {
            return None;
        }
        let dismiss = self.dismiss.clone();
        let live = self.live;
        Some(
            div()
                .absolute()
                .top(measure::CLOSE_INSET)
                .right(measure::CLOSE_INSET)
                .child(
                    IconButton::new(
                        format!("{}.close", self.id),
                        Symbol::Close,
                        self.shown.close_label.clone(),
                    )
                    .variant(IconButtonVariant::Round)
                    .size(ControlSize::Medium)
                    .glyph(Glyph::CONTROL.at(measure::CLOSE_GLYPH))
                    .on_click(move |_, window, cx| {
                        if live {
                            dismiss(Dismissal::CloseButton, window, cx);
                        }
                    }),
                )
                .into_any_element(),
        )
    }

    /// The card's content: the header, the body, the footer and the close
    /// button, in the keyboard's order. While the dialog is open it holds the
    /// keyboard and traps it, and answers Escape.
    fn card(
        &self,
        width: Pixels,
        max_height: Pixels,
        opacity: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let container = &self.container;
        let header = self.header();
        let body = self.body(window, cx);
        let footer = self.footer(body.is_some());
        let close = self.close_button();
        let root = div()
            .id(child_id(&self.element, "card"))
            .relative()
            .w(width)
            .max_h(max_height)
            .flex()
            .flex_col()
            .opacity(opacity)
            .text_size(text::BODY.0)
            .line_height(text::BODY.1)
            .text_color(self.colors.text)
            .child(header)
            .children(body)
            .children(footer)
            .children(close);
        if !self.live {
            // A leaving card takes no input: the layer swallows the pointer,
            // and its controls are not listed for automation either.
            return crate::automation::inert(root.child(div().absolute().inset_0().occlude()))
                .into_any_element();
        }
        let shown = &self.shown;
        let dismiss = self.dismiss.clone();
        let role = if shown.alert {
            accesskit::Role::AlertDialog
        } else {
            accesskit::Role::Dialog
        };
        let node_role = if shown.alert {
            Role::AlertDialog
        } else {
            Role::Dialog
        };
        let mut node = Node::new(self.id.clone(), node_role, shown.title.clone())
            .modal(true)
            .focus(container, window);
        node.description = shown.subtitle.clone();
        root.key_context(CONTEXT)
            .on_action(move |_: &Cancel, window, cx| dismiss(Dismissal::Escape, window, cx))
            .role(role)
            .aria_label(shown.title.clone())
            .when_some(shown.subtitle.clone(), |root, subtitle| {
                root.aria_description(subtitle)
            })
            // The content outside the dialog is inert for assistive technology.
            .a11y_synthetic_children(|builder| {
                builder.parent_node().set_modal();
            })
            .automation(node)
            .focus_trap(child_id(&self.element, "trap"), container)
            .into_any_element()
    }

    /// The scrim over the whole window. While the dialog is open it takes
    /// every press, and a press on it is a dismissal; while it leaves, the
    /// window beneath is live again.
    fn scrim(&self, opacity: f32, window: &Window) -> AnyElement {
        let viewport = window.viewport_size();
        let layer = div()
            .id(child_id(&self.element, "scrim"))
            .w(viewport.width)
            .h(viewport.height)
            .bg(self.colors.scrim)
            .opacity(opacity);
        let layer = if self.live {
            self.dismissing(layer)
        } else {
            layer.into_any_element()
        };
        deferred(anchored().position(point(px(0.), px(0.))).child(layer))
            .with_priority(Layer::Dialog.priority())
            .into_any_element()
    }

    /// The open dialog's scrim: it takes every press, each a dismissal.
    fn dismissing(&self, layer: Stateful<Div>) -> AnyElement {
        let dismiss = self.dismiss.clone();
        layer
            .occlude()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                dismiss(Dismissal::Backdrop, window, cx);
            })
            .automation(Node::new(
                format!("{}.scrim", self.id),
                Role::Region,
                "Backdrop",
            ))
            .into_any_element()
    }
}

impl RenderOnce for Dialog {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        bind_keys(cx);
        let element = ElementId::Name(self.id.clone());
        let state = window.use_keyed_state(element.clone(), cx, |_, cx| DialogState {
            container: cx.focus_handle(),
            open: false,
            shown: None,
            previous_focus: None,
            place_focus: false,
            refused: Refusal::default(),
            slot: Slot::new(),
            anchor: Anchor::new(),
            scroll: ScrollHandle::new(),
        });
        let wanted = self.wanted();
        let open = wanted.is_some();
        let change = state.update(cx, |state, _| state.sync(wanted));
        follow_focus(&state, change, window, cx);

        let card = presence(
            child_id(&element, "card"),
            open,
            &Appearance::dialog(),
            window,
            cx,
        );
        let scrim = presence(
            child_id(&element, "scrim"),
            open,
            &Appearance::scrim(),
            window,
            cx,
        );
        let drawn = card.is_drawn() || scrim.is_drawn();
        let shown = state.read(cx).shown.clone().filter(|_| drawn);
        let Some(shown) = shown else {
            state.update(cx, |state, _| {
                state.slot.hide();
                // Gone: what it showed is no longer needed.
                state.shown = None;
            });
            return div().absolute().into_any_element();
        };

        let colors = cx.theme().colors;
        let refusals = state.read(cx).refused.and(self.refusal);
        let shake = refusal::shake(&element, refusals, window, cx);
        let dismissable = self.dismissable;
        let dismiss: Dismiss = {
            let (state, on_close) = (state.clone(), self.on_close.clone());
            Rc::new(move |reason, window, cx| {
                if dismissable || reason == Dismissal::CloseButton {
                    if let Some(on_close) = &on_close {
                        on_close(&reason, window, cx);
                    }
                } else {
                    state.update(cx, |state, cx| {
                        state.refused.raise();
                        cx.notify();
                    });
                }
            })
        };
        let (container, scroll, slot, anchor) = {
            let state = state.read(cx);
            (
                state.container.clone(),
                state.scroll.clone(),
                state.slot.clone(),
                state.anchor.clone(),
            )
        };
        let draw = Draw {
            id: self.id.clone(),
            element: element.clone(),
            shown,
            live: open,
            colors,
            dismiss,
            container,
            scroll,
        };

        let viewport = window.viewport_size();
        let width = layout::card_width(draw.shown.width, viewport);
        let content = draw.card(
            width,
            layout::card_max_height(viewport),
            card.opacity,
            window,
            cx,
        );
        let chrome = div()
            .size_full()
            .rounded(radius::DIALOG)
            .elevated(Elevation::Dialog, &colors)
            .border_color(mix(colors.hairline(), colors.danger, shake.flash))
            .opacity(card.opacity);
        anchor.point(layout::card_anchor(
            width,
            viewport,
            shake.offset,
            card.offset.y,
        ));
        let surface = Surface::new(
            child_id(&element, "surface"),
            &slot,
            &anchor,
            chrome,
            content,
        )
        .placement(
            Placement::new(Side::Right)
                .align(Align::Center)
                .offset(px(0.)),
        )
        .live(open);
        div()
            .absolute()
            .child(draw.scrim(scrim.opacity, window))
            .child(Overlay::new(Layer::Dialog, surface))
            .into_any_element()
    }
}
