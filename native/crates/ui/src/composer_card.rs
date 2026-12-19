//! The composer card: the message box and its control row on one rounded
//! card, shared by a chat and a new chat (CMP-02, CMP-04, CMP-06, CMP-08,
//! CHP-35; F-076).
//!
//! # Anatomy
//!
//! The [`ComposerPlate`] surface (radius 24, the raised fill, a hairline
//! ring and one soft shadow), holding, top to bottom:
//!
//! 1. The strip above the text ([`ComposerCard::above`]): attachments and
//!    the slash command list, the caller's.
//! 2. The text: 15/22 ([`metrics::COMPOSER_TEXT`]), inset 16 at the sides
//!    and above, 12 above the control row. It grows with its lines from
//!    [`ComposerCard::min_lines`] up to [`metrics::COMPOSER_TEXT_MAX`]
//!    (6 lines), then scrolls inside the box.
//! 3. The control row: at least [`metrics::COMPOSER_ACTIONS_ROW`] high with
//!    12 of it under the controls, 10 at the sides, controls 8 apart, on
//!    one line that never wraps:
//!    - the leading group ([`ComposerCard::leading`]: attach, the chips),
//!      which shrinks first and scrolls sideways under the wheel, with no
//!      bar; an edge where more tools lie out of view fades them into the
//!      card ([`metrics::COMPOSER_EDGE_FADE`], better than the reference,
//!      whose hidden chips cannot be discovered);
//!    - the trailing cluster, after a flexible space, which never shrinks:
//!      the model chip ([`ComposerCard::model`]), the error line
//!      ([`ComposerCard::error`]), Retry ([`ComposerCard::retry`]), then
//!      the actions in the caller's order ([`ComposerCard::action`]: voice,
//!      stop, send).
//! 4. Overlays ([`ComposerCard::overlay`]), such as the menus the row's
//!    chips open: they take no room in the row and are drawn in the
//!    window's deferred pass (see [`crate::overlay`]).
//!
//! # Growth
//!
//! The text box's height follows the text on the reference spring
//! ([`motion::settle`]: stiffness 225, damping 30, critically damped), so a
//! new line opens the card instead of jumping it a line at once (better
//! than the reference, CMP-06). Under reduced motion it takes its height at
//! once. The text is laid out at its own height and measured every frame;
//! while the box catches up, it clips the text. The first height the card
//! shows is taken at once, so a chat that opens with a long draft does not
//! play the growth.
//!
//! # The model chip in a narrow pane
//!
//! The chip is given as a builder of three fits ([`ModelFit`]): whole,
//! without its effort, and its mark alone. Every frame the card measures
//! each and keeps the widest that leaves the leading group room for one
//! control beside the rest of the trailing cluster, in the row as the last
//! frame measured it (CHP-35, adapted: our card degrades with the pane's
//! width instead of turning into a phone composer).
//!
//! # States
//!
//! The card itself has none but the drop ring ([`ComposerCard::drop_target`],
//! and while files are dragged over a card that takes them,
//! [`ComposerCard::on_drop_paths`]: see [`ComposerPlate`]) and the inert text ([`ComposerCard::inert`]): a message box that cannot
//! take a message now (a chat still loading, say) shows its text and its
//! placeholder at [`metrics::COMPOSER_INERT_OPACITY`] and still takes
//! typing (CMP-05);
//! hover, press, focus-visible, selected and disabled belong to the
//! controls it holds, which are the design system's (round icon buttons,
//! pills, the solid send disc).
//!
//! # Automation
//!
//! - `<id>`: region, the caller's label ("Composer").
//! - `<id>.leading`: region "Tools", present when the group holds anything;
//!   its value says which edges fade: `none`, `before`, `after` or `both`.
//! - `<id>.trailing`: region "Send controls"; its value is the model chip's
//!   fit: `full`, `name` or `mark`.
//! - The text field's node is the caller's ([`ComposerCard::text`]).
//!
//! [`ComposerCardState::control_state`] reports the same for the control
//! surface, with the height the text box goes to and the height it shows,
//! and whether files are dragged over the card (`dropping`).
//!
//! # Paste and drop
//!
//! [`ComposerCard::on_paste`] sees what a paste into the text carries
//! before the text takes it, and keeps it when it answers true, such as an
//! image to attach (CMP-24); [`ComposerCard::on_drop_paths`] takes files
//! dropped on the card from the system's file manager (CMP-25).

use crate::automation::{Automation as _, Node, Role};
use crate::floating::ComposerPlate;
use crate::interaction::child_id;
use crate::metrics::{
    COMPOSER_ACTIONS_ROW, COMPOSER_CONTROL, COMPOSER_CONTROL_GAP, COMPOSER_EDGE_FADE,
    COMPOSER_INERT_OPACITY, COMPOSER_TEXT, COMPOSER_TEXT_INSET, COMPOSER_TEXT_MAX,
    COMPOSER_TEXT_TOP, COMPOSER_TOOLBAR_BOTTOM, COMPOSER_TOOLBAR_GAP, COMPOSER_TOOLBAR_INSET,
};
use crate::motion;
use crate::theme::{ActiveTheme as _, Elevation};
use crate::tokens::stroke;
use gpui_kit::base::motion::transition;
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::{Sizable as _, Size as ToolkitSize};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AvailableSpace, Bounds, ClipboardItem, Div, ElementId, Entity, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div,
    linear_color_stop, linear_gradient, px, size,
};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

/// The most lines the text shows before it scrolls inside the box.
pub const MAX_LINES: usize = crate::metrics::COMPOSER_TEXT_LINES;

/// How much of the model chip a row has room for, widest first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModelFit {
    /// The mark, the name and the effort.
    #[default]
    Full,
    /// The mark and the name: the effort is dropped first.
    Name,
    /// The mark alone; the name stays its tooltip and accessible name.
    Mark,
}

impl ModelFit {
    pub const ALL: [ModelFit; 3] = [Self::Full, Self::Name, Self::Mark];

    /// Its name in the automation tree and the control surface.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Name => "name",
            Self::Mark => "mark",
        }
    }
}

/// The widest fit whose measured width is at most `room`, or the narrowest
/// when none is. Before the row was ever measured (`room` is `None`), the
/// whole chip.
pub fn choose_fit(widths: &[(ModelFit, Pixels)], room: Option<Pixels>) -> ModelFit {
    let Some(room) = room else {
        return ModelFit::Full;
    };
    widths
        .iter()
        .find(|(_, width)| *width <= room + px(ROUNDING))
        .or(widths.last())
        .map_or(ModelFit::Full, |(fit, _)| *fit)
}

/// The room the model chip may take on a card `row` wide,
/// beside `rest`, the trailing cluster without the chip, and the leading
/// group's floor of one control when it holds anything.
pub fn model_room(row: Pixels, rest: Pixels, leading: bool) -> Pixels {
    let mut room = row - COMPOSER_TOOLBAR_INSET * 2.;
    if rest > px(0.) {
        room -= rest + COMPOSER_CONTROL_GAP;
    }
    if leading {
        room -= COMPOSER_CONTROL + COMPOSER_CONTROL_GAP;
    }
    room.max(px(0.))
}

/// The widest the error line may be on a card `row` wide (F-077): what is
/// left beside the rest of the trailing cluster (`rest`, which holds the
/// `error` line as last drawn), the model chip at its narrowest (`mark`;
/// zero without a chip) and the leading group's floor of one control. The
/// chip gives way first, then the line.
pub fn error_room(row: Pixels, rest: Pixels, error: Pixels, mark: Pixels, leading: bool) -> Pixels {
    let mut room = row - COMPOSER_TOOLBAR_INSET * 2. - (rest - error);
    if mark > px(0.) {
        room -= mark + COMPOSER_CONTROL_GAP;
    }
    if leading {
        room -= COMPOSER_CONTROL + COMPOSER_CONTROL_GAP;
    }
    room.max(px(0.))
}

/// Which edges of the leading group fade: those beyond which more of it
/// lies out of view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fades {
    #[default]
    None,
    /// Tools lie before the start: the group was scrolled.
    Before,
    /// Tools lie after the end.
    After,
    Both,
}

impl Fades {
    /// From the group's scroll `offset` (zero or less) and its largest
    /// scroll `max`.
    pub fn of(offset: Pixels, max: Pixels) -> Self {
        let before = offset < -px(ROUNDING);
        let after = offset > -(max - px(ROUNDING));
        match (before, after) {
            (false, false) => Self::None,
            (true, false) => Self::Before,
            (false, true) => Self::After,
            (true, true) => Self::Both,
        }
    }

    pub fn before(self) -> bool {
        matches!(self, Self::Before | Self::Both)
    }

    pub fn after(self) -> bool {
        matches!(self, Self::After | Self::Both)
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Before => "before",
            Self::After => "after",
            Self::Both => "both",
        }
    }
}

/// Half a pixel: what rounding to the device grid may leave between two edges.
const ROUNDING: f32 = 0.5;

/// The plate's hairline ring, inside its bounds: the insets are measured
/// from the card's outer edge, as the reference's ring is drawn in its shadow.
const EDGE: Pixels = stroke::HAIRLINE;

/// The height the text box goes to: the text's own height, at least
/// `min_lines` and at most [`COMPOSER_TEXT_MAX`].
pub fn text_target(measured: Pixels, min_lines: usize) -> Pixels {
    let line = COMPOSER_TEXT.1;
    measured
        .max(line * min_lines.max(1) as f32)
        .min(COMPOSER_TEXT_MAX)
}

/// What the card measured on its last frame, and what it showed.
#[derive(Default)]
struct Measures {
    /// The text's own height.
    text: Option<Pixels>,
    /// The text box's height and the height it goes to.
    shown: Option<Pixels>,
    target: Option<Pixels>,
    /// The text box's height as the last frame laid it out: measured with
    /// the dock around it, so the two read the same frame.
    drawn: Option<Pixels>,
    /// The control row's width, its padding and the card's ring included.
    row: Option<Pixels>,
    /// The trailing cluster without the model chip.
    rest: Pixels,
    /// The error line as last drawn, the model chip's narrowest fit, and
    /// whether the leading group holds anything (`error_room`).
    error: Pixels,
    mark: Pixels,
    leading: bool,
    fit: ModelFit,
    fades: Fades,
    /// The text was drawn inert.
    inert: bool,
}

/// What a composer card keeps between frames. The owner keeps one per
/// card it shows and hands it to [`ComposerCard::new`] on every frame;
/// clones share it.
#[derive(Clone, Default)]
pub struct ComposerCardState {
    measures: Rc<RefCell<Measures>>,
    scroll: ScrollHandle,
    /// Files are dragged over the card.
    dropping: Rc<Cell<bool>>,
}

impl ComposerCardState {
    pub fn new() -> Self {
        Self::default()
    }

    /// The text box's height as last drawn.
    pub fn height(&self) -> Option<Pixels> {
        let measures = self.measures.borrow();
        measures.drawn.or(measures.shown)
    }

    /// The height the text box goes to.
    pub fn target(&self) -> Option<Pixels> {
        self.measures.borrow().target
    }

    /// The model chip's fit as last drawn.
    pub fn fit(&self) -> ModelFit {
        self.measures.borrow().fit
    }

    /// The leading group's edge fades as last drawn.
    pub fn fades(&self) -> Fades {
        self.measures.borrow().fades
    }

    /// The widest the error line may be on the next frame, once the row
    /// was measured (F-077).
    pub fn error_room(&self) -> Option<Pixels> {
        let measures = self.measures.borrow();
        let row = measures.row?;
        Some(error_room(
            row,
            measures.rest,
            measures.error,
            measures.mark,
            measures.leading,
        ))
    }

    /// Whether files are dragged over the card now.
    pub fn dropping(&self) -> bool {
        self.dropping.get()
    }

    /// The leading group's scroll, for a caller that brings a tool into view.
    pub fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }

    /// How far the text box still has to travel to its target: positive
    /// while it grows, negative while it shrinks, zero at rest.
    pub fn settling(&self) -> Pixels {
        let measures = self.measures.borrow();
        match (measures.target, measures.drawn.or(measures.shown)) {
            (Some(target), Some(drawn)) => target - drawn,
            _ => px(0.),
        }
    }

    /// The card as the control surface reports it: `height` is the height
    /// the text box goes to, so a reader never sees a spring's frame;
    /// `moving` is the height it shows this frame, which follows the clock.
    pub fn control_state(&self) -> Value {
        let measures = self.measures.borrow();
        let target = measures.target.or(measures.shown);
        json!({
            "height": target.map(|height| height.as_f32()),
            "moving": measures.drawn.or(measures.shown).map(|height| height.as_f32()),
            "fit": measures.fit.key(),
            "fades": measures.fades.key(),
            "inert": measures.inert,
            "dropping": self.dropping.get(),
        })
    }
}

type ModelBuilder = Rc<dyn Fn(ModelFit, &mut Window, &mut App) -> AnyElement>;
type PasteHandler = Rc<dyn Fn(&ClipboardItem, &mut Window, &mut App) -> bool>;
type DropHandler = Rc<dyn Fn(&[PathBuf], &mut Window, &mut App)>;

/// The composer card. See the module documentation.
#[derive(IntoElement)]
pub struct ComposerCard {
    id: SharedString,
    label: SharedString,
    state: ComposerCardState,
    key_context: Option<&'static str>,
    text: Option<(Entity<TextareaState>, Node)>,
    min_lines: usize,
    above: Vec<AnyElement>,
    leading: Vec<AnyElement>,
    model: Option<ModelBuilder>,
    error: Option<AnyElement>,
    retry: Option<AnyElement>,
    actions: Vec<AnyElement>,
    overlays: Vec<AnyElement>,
    drop_target: bool,
    paste: Option<PasteHandler>,
    drop: Option<DropHandler>,
    inert: bool,
}

impl ComposerCard {
    /// `id` is the card's automation id, `label` names its region, such as
    /// "Composer". `state` is the card's own, kept by its owner.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        state: &ComposerCardState,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            state: state.clone(),
            key_context: None,
            text: None,
            min_lines: 1,
            above: Vec::new(),
            leading: Vec::new(),
            model: None,
            error: None,
            retry: None,
            actions: Vec::new(),
            overlays: Vec::new(),
            drop_target: false,
            paste: None,
            drop: None,
            inert: false,
        }
    }

    /// The key context the card's chords are bound in, such as the
    /// composer's, where Enter sends.
    pub fn key_context(mut self, context: &'static str) -> Self {
        self.key_context = Some(context);
        self
    }

    /// The message box: the text's state, owned by the caller and created
    /// with `auto_grow(1, MAX_LINES)`, and its automation node.
    pub fn text(mut self, state: &Entity<TextareaState>, node: Node) -> Self {
        self.text = Some((state.clone(), node));
        self
    }

    /// The least height of the text, in lines: one in a chat, three in a
    /// new chat (PAN-34).
    pub fn min_lines(mut self, lines: usize) -> Self {
        self.min_lines = lines.max(1);
        self
    }

    /// Something above the text, such as the attachment strip.
    pub fn above(mut self, element: impl IntoElement) -> Self {
        self.above.push(element.into_any_element());
        self
    }

    /// A tool of the leading group, in order: attach, then the chips.
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading.push(element.into_any_element());
        self
    }

    /// The model chip, built at the fit the row has room for. The card
    /// calls `build` once per fit to measure it, then once more for the
    /// one it draws, so it must build the same element every time.
    pub fn model(
        mut self,
        build: impl Fn(ModelFit, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.model = Some(Rc::new(build));
        self
    }

    /// The error line beside the actions.
    pub fn error(mut self, element: impl IntoElement) -> Self {
        self.error = Some(element.into_any_element());
        self
    }

    /// The Retry pill after the error line.
    pub fn retry(mut self, element: impl IntoElement) -> Self {
        self.retry = Some(element.into_any_element());
        self
    }

    /// An action at the row's end, in order: voice, stop, send.
    pub fn action(mut self, element: impl IntoElement) -> Self {
        self.actions.push(element.into_any_element());
        self
    }

    /// Something drawn over the card that takes no room in it, such as a
    /// chip's menu.
    pub fn overlay(mut self, element: impl IntoElement) -> Self {
        self.overlays.push(element.into_any_element());
        self
    }

    /// Whether files are dragged over the card, which rings it.
    pub fn drop_target(mut self, drop_target: bool) -> Self {
        self.drop_target = drop_target;
        self
    }

    /// Sees what a paste into the text carries before the text takes it;
    /// answering true keeps it from the text.
    pub fn on_paste(
        mut self,
        handler: impl Fn(&ClipboardItem, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.paste = Some(Rc::new(handler));
        self
    }

    /// Takes files dropped on the card from the system's file manager. The
    /// card rings while they are dragged over it.
    pub fn on_drop_paths(
        mut self,
        handler: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.drop = Some(Rc::new(handler));
        self
    }

    /// Whether the message box cannot take a message now: its text dims,
    /// and it still takes typing (CMP-05, F-084).
    pub fn inert(mut self, inert: bool) -> Self {
        self.inert = inert;
        self
    }
}

/// Measures `bounds` after layout, asking for another frame when the
/// measure changed so the card can follow it.
fn measure(
    read: impl Fn(Bounds<Pixels>, &mut Measures) -> bool + 'static,
    measures: Rc<RefCell<Measures>>,
) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            if read(bounds, &mut measures.borrow_mut()) {
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// A fade over one edge of the leading group, from the card's fill to clear.
/// The error line fades its cut end with it (`crate::composer_error`).
pub(crate) fn edge_fade(fill: Hsla, before: bool, opacity: f32) -> Div {
    let mut clear = fill;
    clear.a = 0.;
    let fade = div()
        .absolute()
        .top_0()
        .bottom_0()
        .w(COMPOSER_EDGE_FADE)
        .opacity(opacity);
    if before {
        fade.left_0().bg(linear_gradient(
            90.,
            linear_color_stop(fill, 0.),
            linear_color_stop(clear, 1.),
        ))
    } else {
        fade.right_0().bg(linear_gradient(
            90.,
            linear_color_stop(clear, 0.),
            linear_color_stop(fill, 1.),
        ))
    }
}

impl ComposerCard {
    /// The text box: the text at its own height in a box that follows it.
    fn text_box(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let (state, node) = self.text.clone()?;
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let measured = self.state.measures.borrow().text;
        // Measured once before it moves: the first height is taken at once.
        let height = measured.map(|measured| {
            let target = text_target(measured, self.min_lines);
            let shown = motion::spring(
                child_id(&id, "text-height"),
                target,
                motion::settle(),
                window,
                cx,
            );
            let mut measures = self.state.measures.borrow_mut();
            measures.target = Some(target);
            measures.shown = Some(shown);
            shown
        });
        self.state.measures.borrow_mut().inert = self.inert;
        let (size, line) = COMPOSER_TEXT;
        let least = line * self.min_lines as f32;
        let text = Textarea::new(&state)
            .appearance(false)
            // The smallest toolkit size keeps the least padding inside the
            // editor: none above and under the text, a little at its sides,
            // which the inset around it takes back.
            .with_size(ToolkitSize::XSmall)
            // It fills the least lines, so a press anywhere in them reaches
            // it, with its text from the top.
            .flex_1()
            .items_start()
            .text_size(size)
            .line_height(line)
            .text_color(colors.text)
            .when_some(self.paste.clone(), |text, handler| {
                text.on_paste(move |item, window, cx| handler(item, window, cx))
            })
            .automation(node);
        let own = div()
            .relative()
            .flex()
            .flex_col()
            .min_h(least)
            .child(text)
            .child(measure(
                |bounds, measures| {
                    let height = Some(bounds.size.height);
                    let changed = measures.text != height;
                    measures.text = height;
                    changed
                },
                self.state.measures.clone(),
            ));
        Some(
            div()
                .px(COMPOSER_TEXT_INSET - ToolkitSize::XSmall.input_px() - EDGE)
                .pt(COMPOSER_TEXT_TOP - EDGE)
                .pb(COMPOSER_TOOLBAR_GAP)
                .when(self.inert, |text| text.opacity(COMPOSER_INERT_OPACITY))
                .child(
                    div()
                        .relative()
                        .overflow_hidden()
                        .when_some(height, |frame, height| frame.h(height))
                        .child(own)
                        .child(measure(
                            |bounds, measures| {
                                measures.drawn = Some(bounds.size.height);
                                // The spring asks for its own frames.
                                false
                            },
                            self.state.measures.clone(),
                        )),
                )
                .into_any_element(),
        )
    }

    /// The leading group, scrolling sideways under its edge fades.
    fn leading_group(&mut self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        if self.leading.is_empty() {
            return None;
        }
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let scroll = &self.state.scroll;
        let fades = Fades::of(scroll.offset().x, scroll.max_offset().x);
        self.state.measures.borrow_mut().fades = fades;
        let fill = colors.elevated_fill(Elevation::Composer);
        let mut faded = |edge: &'static str, shown: bool| {
            transition(
                child_id(&id, edge),
                if shown { 1. } else { 0. },
                motion::state_color(),
                window,
                cx,
            )
        };
        let before = faded("fade-before", fades.before());
        let after = faded("fade-after", fades.after());
        Some(
            div()
                .relative()
                .min_w_0()
                .flex()
                .items_center()
                .child(
                    div()
                        .id(child_id(&id, "leading"))
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(COMPOSER_CONTROL_GAP)
                        .overflow_x_scroll()
                        .track_scroll(scroll)
                        // A tool keeps its width: the group scrolls instead.
                        .children(
                            std::mem::take(&mut self.leading)
                                .into_iter()
                                .map(|tool| div().flex_none().child(tool)),
                        ),
                )
                .when(before > 0., |group| {
                    group.child(edge_fade(fill, true, before))
                })
                .when(after > 0., |group| {
                    group.child(edge_fade(fill, false, after))
                })
                .automation(
                    Node::new(format!("{}.leading", self.id), Role::Region, "Tools")
                        .value(fades.key()),
                )
                .into_any_element(),
        )
    }

    /// The model chip at the fit the row has room for.
    fn model_chip(&self, leading: bool, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let build = self.model.clone()?;
        let room = {
            let measures = self.state.measures.borrow();
            measures
                .row
                .map(|row| model_room(row, measures.rest, leading))
        };
        let fit = match room {
            None => ModelFit::Full,
            Some(_) => {
                let widths: Vec<(ModelFit, Pixels)> = ModelFit::ALL
                    .into_iter()
                    .map(|fit| {
                        let mut chip = build(fit, window, cx);
                        let space = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
                        (fit, chip.layout_as_root(space, window, cx).width)
                    })
                    .collect();
                self.state.measures.borrow_mut().mark = widths
                    .iter()
                    .find(|(fit, _)| *fit == ModelFit::Mark)
                    .map_or(px(0.), |(_, width)| *width);
                choose_fit(&widths, room)
            }
        };
        self.state.measures.borrow_mut().fit = fit;
        Some(build(fit, window, cx))
    }
}

impl RenderOnce for ComposerCard {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text = self.text_box(window, cx);
        let leading = self.leading_group(window, cx);
        let model = self.model_chip(leading.is_some(), window, cx);
        let fit = self.state.measures.borrow().fit;
        let measures = self.state.measures.clone();
        {
            // What the error line's room is read from (`error_room`).
            let mut kept = measures.borrow_mut();
            kept.leading = leading.is_some();
            if self.error.is_none() {
                kept.error = px(0.);
            }
            if self.model.is_none() {
                kept.mark = px(0.);
            }
        }

        let rest = div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(COMPOSER_CONTROL_GAP)
            .children(self.error.take().map(|error| {
                // Measured, so the line takes what the row leaves it.
                div().relative().flex_none().child(error).child(measure(
                    |bounds, measures| {
                        let changed = measures.error != bounds.size.width;
                        measures.error = bounds.size.width;
                        changed
                    },
                    measures.clone(),
                ))
            }))
            .children(self.retry.take())
            .children(std::mem::take(&mut self.actions))
            .child(measure(
                |bounds, measures| {
                    let changed = measures.rest != bounds.size.width;
                    measures.rest = bounds.size.width;
                    changed
                },
                measures.clone(),
            ));
        let trailing = div()
            .ml_auto()
            .flex_none()
            .flex()
            .items_center()
            .gap(COMPOSER_CONTROL_GAP)
            .children(model)
            .child(rest)
            .automation(
                Node::new(
                    format!("{}.trailing", self.id),
                    Role::Region,
                    "Send controls",
                )
                .value(fit.key()),
            );
        // The row measures itself after its groups, so the scroll it reads
        // is this frame's.
        let scroll = self.state.scroll.clone();
        let row = div()
            .relative()
            .flex()
            .items_center()
            .gap(COMPOSER_CONTROL_GAP)
            .min_h(COMPOSER_ACTIONS_ROW - EDGE)
            .px(COMPOSER_TOOLBAR_INSET - EDGE)
            .pb(COMPOSER_TOOLBAR_BOTTOM - EDGE)
            .children(leading)
            .child(trailing)
            .child(measure(
                move |bounds, measures| {
                    // Inside the ring: the card's width less its two edges.
                    let width = Some(bounds.size.width + EDGE * 2.);
                    let fades = Fades::of(scroll.offset().x, scroll.max_offset().x);
                    let changed = measures.row != width || measures.fades != fades;
                    measures.row = width;
                    changed
                },
                measures,
            ));

        let dropping = self.state.dropping.clone();
        let plate = ComposerPlate::new(self.id.clone(), self.label.clone())
            .drop_target(self.drop_target)
            .when_some(self.drop.take(), |plate, handler| {
                plate.on_drop_paths(dropping, move |paths, window, cx| {
                    handler(paths, window, cx)
                })
            })
            .children(std::mem::take(&mut self.above))
            .children(text)
            .child(row)
            .when(!self.overlays.is_empty(), |plate| {
                plate.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .children(std::mem::take(&mut self.overlays)),
                )
            });
        div()
            .w_full()
            .when_some(self.key_context, |card, context| card.key_context(context))
            .child(plate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_widest_fit_that_has_room_is_kept() {
        let widths = [
            (ModelFit::Full, px(180.)),
            (ModelFit::Name, px(120.)),
            (ModelFit::Mark, px(44.)),
        ];
        assert_eq!(choose_fit(&widths, None), ModelFit::Full);
        assert_eq!(choose_fit(&widths, Some(px(400.))), ModelFit::Full);
        assert_eq!(choose_fit(&widths, Some(px(180.))), ModelFit::Full);
        assert_eq!(choose_fit(&widths, Some(px(179.))), ModelFit::Name);
        assert_eq!(choose_fit(&widths, Some(px(120.))), ModelFit::Name);
        assert_eq!(choose_fit(&widths, Some(px(100.))), ModelFit::Mark);
        // With no room at all, the mark stays: the chip never vanishes.
        assert_eq!(choose_fit(&widths, Some(px(0.))), ModelFit::Mark);
        assert_eq!(choose_fit(&[], Some(px(0.))), ModelFit::Full);
    }

    #[test]
    fn the_room_leaves_the_rest_of_the_cluster_and_one_tool() {
        // 400 wide: 10 each side, send (28) and its gap, attach and its gap.
        assert_eq!(
            model_room(px(400.), px(28.), true),
            px(400. - 20. - 36. - 36.)
        );
        assert_eq!(model_room(px(400.), px(28.), false), px(400. - 20. - 36.));
        assert_eq!(model_room(px(400.), px(0.), false), px(380.));
        assert_eq!(model_room(px(30.), px(28.), true), px(0.));
    }

    #[test]
    fn an_edge_fades_where_tools_lie_out_of_view() {
        assert_eq!(Fades::of(px(0.), px(0.)), Fades::None);
        assert_eq!(Fades::of(px(0.), px(120.)), Fades::After);
        assert_eq!(Fades::of(px(-60.), px(120.)), Fades::Both);
        assert_eq!(Fades::of(px(-120.), px(120.)), Fades::Before);
        // Rounding to the device grid leaves no fade.
        assert_eq!(Fades::of(px(-0.3), px(0.4)), Fades::None);
        assert!(Fades::Both.before() && Fades::Both.after());
        assert!(!Fades::After.before() && Fades::After.after());
    }

    #[test]
    fn the_text_grows_from_its_least_lines_to_six() {
        let line = COMPOSER_TEXT.1;
        assert_eq!(text_target(line, 1), line);
        assert_eq!(text_target(line * 2., 1), line * 2.);
        assert_eq!(text_target(line, 3), line * 3.);
        assert_eq!(text_target(line * 10., 1), COMPOSER_TEXT_MAX);
        assert_eq!(COMPOSER_TEXT_MAX, line * MAX_LINES as f32);
    }

    #[test]
    fn every_fit_and_fade_has_its_own_key() {
        let fits: std::collections::HashSet<_> = ModelFit::ALL.iter().map(|f| f.key()).collect();
        assert_eq!(fits.len(), 3);
        let fades = [Fades::None, Fades::Before, Fades::After, Fades::Both].map(Fades::key);
        assert_eq!(fades, ["none", "before", "after", "both"]);
    }
}
