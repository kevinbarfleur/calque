//! Text fields: one line, a search field, and several lines.
//!
//! # Anatomy
//!
//! A column, as wide as its container:
//!
//! - An optional label above the box ([`TextField::labelled`]): 12/18,
//!   semibold, secondary text, 4 px above the box (SET-27, PLT-21, 10-gaps
//!   13). Pressing it focuses the field, as a form label does; it is the
//!   node `<id>.label`, role text. Without it the label is still the field's
//!   accessible name, and the placeholder when none is given (PRM-48: "the
//!   prompt is both the placeholder and the accessible name").
//! - The box ([`FieldSize`]): a plate of the ink wash with a hairline edge
//!   (PRM-39), 13 px text in the primary text colour. Regular boxes (forms
//!   and dialogs) are 32 px high with radius 8 and 10 px on each side of the
//!   text (PRM-48, PRM-39); compact boxes (settings rows) are 28 px high with
//!   radius 6, 8 px before the text and 4 px after it (SET-27, PLT-21).
//! - In the box, in order: an optional leading glyph (14 px, tertiary), the
//!   text with its placeholder in the tertiary colour (11-gaps 12), and one
//!   trailing slot: the clear button or, while busy, the loader.
//! - The clear button ([`TextField::clearable`]): a 20 px disc on the plate
//!   wash with a 10 px cross, named "Clear <label>" (SET-27, PLT-22), shown
//!   while the field holds text it can edit. It sits as far from the box's
//!   end as from its top and bottom.
//! - An optional error line under the box ([`TextField::error`]): 12 px in
//!   the danger colour, 4 px below it.
//!
//! The search field ([`TextField::search`]) adds the search glyph and the
//! clear button. A field of several lines ([`TextField::multiline`]) keeps
//! the box's padding around its text, grows as its state allows, and has no
//! clear button. No source asks for a character counter, so there is none.
//!
//! # States
//!
//! - Rest: the plate wash and the hairline.
//! - Hover: the plate moves to the hover wash on the timed fill. The
//!   reference has no hover style (PRM-39); ours answers the pointer like
//!   every other control.
//! - Focus: the stronger hover wash and the achromatic focus ring, fading in
//!   over 120 ms, whatever brought focus, a click included. This is the
//!   design system's one exception to its keyboard-only ring: buttons and
//!   other controls ring only for the keyboard, but a field's focus is the
//!   main sign of where typing goes, so it shows on every focus, as the
//!   reference (PRM-39, SET-27) and both platforms' fields do. The reference
//!   focuses in its one blue (PRM-39) or an accent outline (SET-27) that
//!   appears at once; ours keeps the one achromatic ring, timed. The node is
//!   focus-visible whenever the ring shows.
//! - Filled: the clear button appears. The value is the node's value.
//! - Disabled: the plate, the edge, the label and the chrome at the disabled
//!   opacity; the toolkit dims the text; the field takes no focus.
//! - Read-only: no plate, only the hairline; it takes focus, so its text can
//!   be selected and copied, and it refuses edits. The node is read-only.
//! - Invalid: the hairline turns to the danger colour over the state colour
//!   timing and the error line shows; the node is invalid and its
//!   description is the error.
//! - Busy: the loader takes the trailing slot (after its own 200 ms delay);
//!   the text stays editable, as a search refines while its results load.
//! - Refused: the box shakes once (see [`crate::refusal`]); under reduced
//!   motion its edge flashes the danger colour instead.
//!
//! # Keys
//!
//! Enter submits a one-line field ([`TextField::on_submit`]); a field of
//! several lines takes Enter and Shift+Enter as line breaks and submits on
//! Ctrl+Enter (Cmd+Enter on macOS). Escape cancels ([`TextField::on_cancel`]);
//! in a search field that holds text, Escape first empties it. Without a
//! handler both keys go on to the surface around the field, such as a dialog.
//! The field never empties itself on Escape: a form keeps its values until
//! its owner drops them (README, improvement 31).
//!
//! # What the toolkit gives, and what this adds
//!
//! The text is the toolkit's input (`gpui_kit::component::input`). Its state,
//! [`InputState`] for one line and [`TextareaState`] for several, is created
//! by the view that owns the value and outlives every frame. The toolkit
//! brings, and this module reuses as it is:
//!
//! - text input: the state is the window's input handler, so typed
//!   characters, dead keys, accents, emoji and input method compositions
//!   (with their marked range) arrive the way the platform delivers them,
//!   and so does the control surface's `ui.type`;
//! - selection with the pointer and the keyboard, the clipboard (Ctrl+C, X,
//!   V and the context menu), undo and redo (Ctrl+Z, Ctrl+Y) with typing
//!   coalesced into one step;
//! - the platform accessibility node: role text input, the label given
//!   here, the value (withheld for a masked field). The placeholder is drawn
//!   here in the design system's colour, so that node does not carry it.
//!
//! This module draws the box, the label, the placeholder, the glyphs, the
//! clear button, the loader and the error line, maps Enter and Escape, plays
//! the refusal and records the automation node: role text field, the label,
//! the value (a masked field shows one dot per character), the error as the
//! description, and the hovered, focused, focus-visible, disabled,
//! read-only, busy and invalid states. The node keeps the input's focus handle, so the control surface
//! gives the keyboard to the text itself.
//!
//! The owner listens to the state for changes (`InputEvent::Change`) and
//! reads its value. The field reads the state while it renders, so the
//! framework redraws the view around it whenever the state changes, cached
//! or not, and the clear button, the placeholder and the node stay right.

use crate::Loader;
use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::icon::{Face, Glyph, Symbol};
use crate::interaction::{Fill, Interaction, TrackInteraction as _, child_id, tracker};
use crate::motion;
use crate::refusal::{self, Refusal};
use crate::theme::{ActiveTheme as _, mix};
use crate::tokens::{self, field, glyph, radius, space, stroke, text};
use gpui_kit::base::motion::transition;
use gpui_kit::component::input::{Enter, Escape, Input, InputState, Textarea, TextareaState};
use gpui_kit::component::{Sizable as _, Size as ToolkitSize};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, Entity, FocusHandle, Focusable as _, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, RenderOnce,
    SharedString, StatefulInteractiveElement as _, Styled, Window, div,
};
use std::rc::Rc;

/// The leading glyph, such as the search field's magnifier.
const LEADING_GLYPH: Glyph = Glyph::new(glyph::MD, stroke::GLYPH);
/// The clear button's cross, 10 px as the reference draws it (SET-27).
const CLEAR_GLYPH: Glyph = Glyph::new(glyph::XXS, stroke::GLYPH);
/// The loader in the trailing slot (ICO-15: 14 or 16 inside a control).
const LOADER_SIZE: Pixels = glyph::MD;
/// What a masked value shows in the automation tree, once per character.
const MASK: &str = "\u{2022}";

/// The size of a field's box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FieldSize {
    /// Forms and dialogs: 32 px high, radius 8, 10 px from the text to
    /// each side (PRM-48, PRM-39).
    #[default]
    Regular,
    /// Settings rows: 28 px high, radius 6, 8 px before the text and 4 px
    /// after it (SET-27, PLT-21).
    Compact,
}

impl FieldSize {
    /// The box's height; a field of several lines starts at it.
    pub fn height(self) -> Pixels {
        match self {
            Self::Regular => field::HEIGHT,
            Self::Compact => field::COMPACT_HEIGHT,
        }
    }

    pub fn radius(self) -> Pixels {
        match self {
            Self::Regular => field::RADIUS,
            Self::Compact => field::COMPACT_RADIUS,
        }
    }

    /// From the box's leading edge to the glyph or the text.
    pub fn leading(self) -> Pixels {
        match self {
            Self::Regular => field::PADDING,
            Self::Compact => field::COMPACT_LEADING,
        }
    }

    /// From the trailing control to the box's end, and above and below it,
    /// so the control sits in the box's corner square.
    pub fn control_inset(self) -> Pixels {
        (self.height() - clear_side()) / 2.
    }

    /// From the last part of the box to its end: the trailing control's
    /// inset when there is one; otherwise the leading padding, except the
    /// compact box, which keeps 4 px after its text (SET-27).
    pub fn trailing(self, with_control: bool) -> Pixels {
        match self {
            Self::Regular if !with_control => self.leading(),
            _ => self.control_inset(),
        }
    }

    /// Above and below the first line of a field of several lines, so that
    /// line sits where a one-line field's text does.
    pub fn line_inset(self) -> Pixels {
        (self.height() - text::BODY.1) / 2.
    }
}

/// The side of the clear button's disc ([`field::CLEAR`]).
pub fn clear_side() -> Pixels {
    field::CLEAR
}

/// What Escape does in a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscapeOutcome {
    /// Empty the field and keep the focus in it.
    Clear,
    /// Run the cancel handler, or let the surface around the field have it.
    Cancel,
}

/// Escape empties a search field that holds text it can edit; otherwise it
/// cancels.
pub fn escape_outcome(clears: bool, empty: bool) -> EscapeOutcome {
    if clears && !empty {
        EscapeOutcome::Clear
    } else {
        EscapeOutcome::Cancel
    }
}

/// What the automation tree shows as the field's value: the text, or one
/// dot per character for a masked field, so a secret never leaves it.
pub fn automation_value(value: &str, masked: bool) -> SharedString {
    if masked {
        MASK.repeat(value.chars().count()).into()
    } else {
        SharedString::new(value)
    }
}

/// The toolkit state that holds the text.
#[derive(Clone)]
enum Text {
    Line(Entity<InputState>),
    Lines(Entity<TextareaState>),
}

impl Text {
    fn value(&self, cx: &App) -> SharedString {
        match self {
            Self::Line(state) => state.read(cx).value(),
            Self::Lines(state) => state.read(cx).value(),
        }
    }

    fn is_masked(&self, cx: &App) -> bool {
        match self {
            Self::Line(state) => state.read(cx).presentation().is_masked(),
            Self::Lines(state) => state.read(cx).presentation().is_masked(),
        }
    }

    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self {
            Self::Line(state) => state.focus_handle(cx),
            Self::Lines(state) => state.focus_handle(cx),
        }
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Line(state) => state.update(cx, |state, cx| state.focus(window, cx)),
            Self::Lines(state) => state.update(cx, |state, cx| state.focus(window, cx)),
        }
    }

    fn clean(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Line(state) => state.update(cx, |state, cx| state.clean(window, cx)),
            Self::Lines(state) => state.update(cx, |state, cx| state.clean(window, cx)),
        }
    }
}

type SubmitHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type CancelHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct TextField {
    id: SharedString,
    label: SharedString,
    text: Text,
    size: FieldSize,
    labelled: bool,
    placeholder: Option<SharedString>,
    leading: Option<Face>,
    clearable: bool,
    clears_on_escape: bool,
    error: Option<SharedString>,
    disabled: bool,
    read_only: bool,
    busy: bool,
    refusal: Refusal,
    command: Option<SharedString>,
    preview: Option<Interaction>,
    preview_focus: bool,
    on_submit: Option<SubmitHandler>,
    on_cancel: Option<CancelHandler>,
}

impl TextField {
    fn with_text(id: impl Into<SharedString>, label: impl Into<SharedString>, text: Text) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            text,
            size: FieldSize::default(),
            labelled: false,
            placeholder: None,
            leading: None,
            clearable: false,
            clears_on_escape: false,
            error: None,
            disabled: false,
            read_only: false,
            busy: false,
            refusal: Refusal::default(),
            command: None,
            preview: None,
            preview_focus: false,
            on_submit: None,
            on_cancel: None,
        }
    }

    /// A one-line field over `state`, which the owner keeps. `id` is the
    /// automation id, a dotted path derived from data; `label` names the
    /// field.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        state: &Entity<InputState>,
    ) -> Self {
        Self::with_text(id, label, Text::Line(state.clone()))
    }

    /// A search field: the search glyph, the clear button, and Escape that
    /// empties it before it cancels.
    pub fn search(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        state: &Entity<InputState>,
    ) -> Self {
        let mut field = Self::new(id, label, state).leading(Symbol::Search);
        field.clearable = true;
        field.clears_on_escape = true;
        field
    }

    /// A field of several lines over `state`. Its rows and growth are the
    /// state's (`rows`, `auto_grow`).
    pub fn multiline(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        state: &Entity<TextareaState>,
    ) -> Self {
        Self::with_text(id, label, Text::Lines(state.clone()))
    }

    pub fn size(mut self, size: FieldSize) -> Self {
        self.size = size;
        self
    }

    /// Draws the label above the box.
    pub fn labelled(mut self) -> Self {
        self.labelled = true;
        self
    }

    /// The text shown while the field is empty. Give it here, not to the
    /// state, so it takes the design system's colour.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// A glyph before the text.
    pub fn leading(mut self, face: impl Into<Face>) -> Self {
        self.leading = Some(face.into());
        self
    }

    /// Shows the clear button while the field holds text. One-line fields only.
    pub fn clearable(mut self) -> Self {
        self.clearable = true;
        self
    }

    /// Marks the value as refused, with the reason shown under the box.
    pub fn error(mut self, error: Option<impl Into<SharedString>>) -> Self {
        self.error = error.map(Into::into);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows the text for reading, selecting and copying, and refuses edits.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Something the value started is running, such as a search.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// The owner's refusals: each new one shakes the box once.
    pub fn refusal(mut self, refusal: Refusal) -> Self {
        self.refusal = refusal;
        self
    }

    /// The id of the command the field runs on submit, from the
    /// application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Called with the value on Enter, or Ctrl+Enter in a field of several lines.
    pub fn on_submit(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_submit = Some(Rc::new(handler));
        self
    }

    /// Called on Escape, after a search field had nothing left to empty.
    pub fn on_cancel(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    /// Draws the field in a fixed pointer state, for the component gallery.
    pub fn preview(mut self, interaction: Interaction) -> Self {
        self.preview = Some(interaction);
        self
    }

    /// Draws the field focused, for the component gallery.
    pub fn preview_focus(mut self) -> Self {
        self.preview_focus = true;
        self
    }
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let input = self.text.clone();
        let multi = matches!(input, Text::Lines(_));
        let size = self.size;
        let enabled = !self.disabled;
        let editable = enabled && !self.read_only;

        let value = input.value(cx);
        let empty = value.is_empty();
        let focus_handle = input.focus_handle(cx);
        let focused = enabled && (self.preview_focus || focus_handle.is_focused(window));
        // Unlike other controls, a field rings on any focus: see "Focus" above.
        let ring_visible = focused;

        let pointer = tracker(&id, window, cx);
        let interaction = self.preview.unwrap_or(*pointer.read(cx));
        let ladder = colors.state;
        let fill = if self.read_only {
            Fill::fixed(0.)
        } else if focused {
            Fill::fixed(ladder.plate_hover)
        } else {
            Fill {
                rest: ladder.plate,
                hover: ladder.plate_hover,
                pressed: ladder.plate_hover,
            }
        };
        let plate = fill.sample(&id, interaction, enabled, window, cx);
        let invalid = transition(
            (id.clone(), "invalid"),
            if self.error.is_some() { 1. } else { 0. },
            motion::state_color(),
            window,
            cx,
        );
        let shake = refusal::shake(&id, self.refusal, window, cx);
        let edge = mix(colors.hairline(), colors.danger, invalid.max(shake.flash));
        let dim = |color: Hsla| {
            if enabled {
                color
            } else {
                Hsla {
                    a: color.a * tokens::DISABLED_OPACITY,
                    ..color
                }
            }
        };
        let ring = focus::ring(&id, ring_visible, size.radius(), window, cx);

        let show_clear = self.clearable && editable && !empty && !self.busy && !multi;
        let trailing: Option<AnyElement> = if self.busy {
            Some(
                Loader::new(format!("{}.loader", self.id))
                    .size(LOADER_SIZE)
                    .into_any_element(),
            )
        } else if show_clear {
            Some(clear_button(&self.id, &self.label, &input, window, cx).into_any_element())
        } else {
            None
        };
        let placeholder = self
            .placeholder
            .clone()
            .or_else(|| (!self.labelled).then(|| self.label.clone()))
            .filter(|_| empty);

        let mut node = Node::new(self.id.clone(), Role::TextField, self.label.clone())
            .value(automation_value(&value, input.is_masked(cx)))
            .hovered(enabled && interaction.hovered)
            .focused(focused)
            .focus_visible(ring_visible)
            .disabled(self.disabled)
            .read_only(self.read_only)
            .busy(self.busy)
            .invalid(self.error.is_some());
        if enabled {
            node = node.focusable(&focus_handle);
        }
        node.description = self.error.clone();
        node.command = self.command.clone();

        let (font_size, line_height) = text::BODY;
        let editor = match &input {
            Text::Line(state) => {
                let line = Input::new(state)
                    .appearance(false)
                    .disabled(self.disabled)
                    .readonly(self.read_only)
                    .aria_label(self.label.clone())
                    .accessibility_id(self.id.clone())
                    .p_0()
                    .text_size(font_size)
                    .line_height(line_height)
                    .text_color(colors.text);
                // `Input::h_full` is for several lines only: a single line
                // would keep the toolkit's 32 px and sit 3 px low in a
                // compact box.
                Styled::h_full(line).into_any_element()
            }
            Text::Lines(state) => Textarea::new(state)
                .appearance(false)
                .disabled(self.disabled)
                .readonly(self.read_only)
                .aria_label(self.label.clone())
                .accessibility_id(self.id.clone())
                // The smallest toolkit size keeps the least padding inside
                // the editor; the box adds the rest around it.
                .with_size(ToolkitSize::XSmall)
                .text_size(font_size)
                .line_height(line_height)
                .text_color(colors.text)
                .into_any_element(),
        };
        let editor_inset_x = ToolkitSize::XSmall.input_px();
        let editor_inset_y = ToolkitSize::XSmall.input_py();

        let body =
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .when(!multi, |body| body.h_full())
                .when_some(placeholder, |body, placeholder| {
                    body.child(
                        div()
                            .absolute()
                            .text_size(font_size)
                            .line_height(line_height)
                            .text_color(dim(colors.text_tertiary))
                            .map(|layer| {
                                if multi {
                                    layer
                                        .top(editor_inset_y)
                                        .left(editor_inset_x)
                                        .right(editor_inset_x)
                                        .child(placeholder)
                                } else {
                                    layer.inset_0().flex().items_center().child(
                                        div().flex_1().min_w_0().truncate().child(placeholder),
                                    )
                                }
                            }),
                    )
                })
                .child(editor);

        let on_submit = self.on_submit.clone();
        let on_cancel = self.on_cancel.clone();
        let clears_on_escape = self.clears_on_escape && editable;
        let frame = div()
            .id(id.clone())
            .relative()
            .left(shake.offset)
            .flex()
            .flex_row()
            .gap(space::SM)
            .rounded(size.radius())
            .bg(dim(colors.wash(plate)))
            .border(stroke::HAIRLINE)
            .border_color(dim(edge))
            // Every inset is measured from the box's outer edge, so the
            // hairline, which lies inside the box, comes off the padding.
            .pl(if multi {
                size.leading() - editor_inset_x - stroke::HAIRLINE
            } else {
                size.leading() - stroke::HAIRLINE
            })
            .when(!multi, |frame| {
                frame
                    .items_center()
                    .h(size.height())
                    .pr(size.trailing(trailing.is_some()) - stroke::HAIRLINE)
            })
            .when(multi, |frame| {
                frame
                    .items_start()
                    .min_h(size.height())
                    .pr(size.leading() - editor_inset_x - stroke::HAIRLINE)
                    .py(size.line_inset() - editor_inset_y - stroke::HAIRLINE)
            })
            .when(enabled, |frame| {
                let input = input.clone();
                frame
                    .cursor_text()
                    .track_interaction(&pointer)
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        // A press on the box's padding gives the text the
                        // keyboard; a press on the text already did.
                        if !window.default_prevented() {
                            input.focus(window, cx);
                        }
                    })
            })
            .when_some(on_submit, |frame, handler| {
                let input = input.clone();
                frame.on_action(move |_: &Enter, window, cx| {
                    let value = input.value(cx);
                    handler(&value, window, cx);
                })
            })
            .when(clears_on_escape || on_cancel.is_some(), |frame| {
                let input = input.clone();
                frame.on_action(move |_: &Escape, window, cx| {
                    let empty = input.value(cx).is_empty();
                    match (escape_outcome(clears_on_escape, empty), &on_cancel) {
                        (EscapeOutcome::Clear, _) => input.clean(window, cx),
                        (EscapeOutcome::Cancel, Some(handler)) => handler(window, cx),
                        (EscapeOutcome::Cancel, None) => cx.propagate(),
                    }
                })
            })
            .when_some(self.leading, |frame, face| {
                frame.child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .when(multi, |slot| slot.h(line_height).mt(editor_inset_y))
                        .child(LEADING_GLYPH.face(face, dim(colors.text_tertiary))),
                )
            })
            .child(body)
            .when_some(trailing, |frame, trailing| {
                frame.child(
                    div()
                        .flex_none()
                        .size(clear_side())
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(trailing),
                )
            })
            .child(ring)
            .automation(node);

        let label_color = dim(colors.text_secondary);
        // The label takes presses for its field, so it has a node of its own.
        let label_node = Node::new(format!("{}.label", self.id), Role::Text, self.label.clone());
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(space::XS)
            .when(self.labelled, |column| {
                let input = input.clone();
                column.child(
                    div()
                        .text_size(text::LABEL.0)
                        .line_height(text::LABEL.1)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(label_color)
                        .when(enabled, |label| {
                            // Pressing the label focuses its field, as a form label does.
                            label.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                input.focus(window, cx)
                            })
                        })
                        .child(self.label.clone())
                        .automation(label_node),
                )
            })
            .child(frame)
            .when_some(self.error, |column, error| {
                column.child(
                    div()
                        .text_size(text::SMALL.0)
                        .line_height(text::SMALL.1)
                        .text_color(dim(colors.danger))
                        .child(error),
                )
            })
    }
}

/// The disc that empties the field and leaves the keyboard in it. It is no
/// tab stop: the keyboard empties a field with its own keys.
fn clear_button(
    field: &SharedString,
    label: &SharedString,
    input: &Text,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let colors = cx.theme().colors;
    let id = child_id(&ElementId::Name(field.clone()), "clear");
    let pointer = tracker(&id, window, cx);
    let interaction = *pointer.read(cx);
    let plate = Fill::plate(cx).sample(&id, interaction, true, window, cx);
    let node = Node::new(
        format!("{field}.clear"),
        Role::IconButton,
        format!("Clear {label}"),
    )
    .hovered(interaction.hovered)
    .pressed(interaction.is_pressed());
    let input = input.clone();
    div()
        .id(id)
        .flex_none()
        .size(clear_side())
        .rounded(radius::PILL)
        .bg(colors.wash(plate))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .track_interaction(&pointer)
        .on_click(move |_, window, cx| {
            input.clean(window, cx);
            input.focus(window, cx);
        })
        .child(CLEAR_GLYPH.face(Symbol::Close, colors.text_secondary))
        .automation(node)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::px;

    #[test]
    fn the_boxes_have_the_reference_geometry() {
        let regular = FieldSize::Regular;
        assert_eq!(regular.height(), px(32.));
        assert_eq!(regular.radius(), px(8.));
        assert_eq!(regular.leading(), px(10.));
        assert_eq!(regular.trailing(false), px(10.));
        let compact = FieldSize::Compact;
        assert_eq!(compact.height(), px(28.));
        assert_eq!(compact.radius(), px(6.));
        assert_eq!(compact.leading(), px(8.));
        assert_eq!(compact.trailing(false), px(4.));
        assert_eq!(compact.trailing(true), px(4.));
        assert_eq!(clear_side(), px(20.));
    }

    #[test]
    fn the_trailing_control_sits_in_the_corner_square() {
        for size in [FieldSize::Regular, FieldSize::Compact] {
            let inset = size.control_inset();
            assert_eq!(inset * 2. + clear_side(), size.height(), "{size:?}");
            assert_eq!(size.trailing(true), inset);
        }
    }

    #[test]
    fn a_field_of_several_lines_starts_its_text_where_one_line_does() {
        for size in [FieldSize::Regular, FieldSize::Compact] {
            assert_eq!(size.line_inset() * 2. + text::BODY.1, size.height());
        }
    }

    #[test]
    fn escape_empties_a_search_with_text_then_cancels() {
        assert_eq!(escape_outcome(true, false), EscapeOutcome::Clear);
        assert_eq!(escape_outcome(true, true), EscapeOutcome::Cancel);
        assert_eq!(escape_outcome(false, false), EscapeOutcome::Cancel);
        assert_eq!(escape_outcome(false, true), EscapeOutcome::Cancel);
    }

    #[test]
    fn a_masked_value_never_reaches_the_tree() {
        assert_eq!(automation_value("hunter2", false).as_ref(), "hunter2");
        let masked = automation_value("Café🚀", true);
        assert_eq!(masked.as_ref(), MASK.repeat(5));
        assert!(!masked.contains('C'));
        assert_eq!(automation_value("", true).as_ref(), "");
    }
}
