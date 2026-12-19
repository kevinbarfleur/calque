//! The agent's plan: its checklist row in the transcript, the marks of its
//! steps, and the composer chip that counts the open steps with its list
//! (F-096: TRC-28, CHP-12 on the chip shape of CHP-02 and the shared
//! popover of CHP-16; owner questions 06 Q2 and 12 Q8, default 24).
//!
//! # The row
//!
//! [`PlanRow`]: a column with one line per step, each at least
//! [`ACTIVITY_ROW`] high: the step's mark ([`StepMark`], [`glyph::STEP`] in
//! the [`ACTIVITY_LEAD`] box every glyph of the transcript stands in), 8 px,
//! then its title at the reading size on one line with an ellipsis (TRC-28).
//!
//! | Step | Mark | Mark ink | Title ink |
//! | --- | --- | --- | --- |
//! | done | [`Symbol::StepDone`] | tertiary | tertiary |
//! | active | [`Symbol::StepActive`] | text | text |
//! | pending | [`Symbol::StepPending`] | tertiary | secondary |
//!
//! The row is read, never acted on (TRC-28: "the row is not interactive"):
//! hover, pressed, focus, selected and disabled do not apply.
//!
//! # Motion
//!
//! A step that changes state crossfades: its three marks are stacked and
//! each fades to its share, and its title's ink follows, over the
//! [`motion::state_color`] timing, where the reference swapped them at once
//! (README "Better than the original" 51). Colour and opacity keep their
//! timing under reduced motion, since nothing moves.
//!
//! # The chip and its list
//!
//! [`PlanChip`]: the shared chip body ([`Chip`]) with the checklist glyph
//! and the count of open steps as its label, no label once every step is
//! done (CHP-12: the count only when there is one). [`PlanList`]: the
//! steps in the row's shared popover ([`ChipList`]), one read-only row per
//! step led by its mark and valued by its state.
//!
//! # Automation
//!
//! The row is the list `<id>` named "Plan" and valued by its progress ("2
//! of 5 done"); each step is `<id>.step.<n>`, from 1, named by its title
//! and valued `done`, `active` or `pending`; its mark is `<step>.mark`,
//! named by the state it shows ("Done", "In progress", "Not started") and
//! valued by the marks drawn, two while they crossfade ("active,pending"). The chip is a button named by
//! [`chip_name`], valued by the count. The list is `<id>.list` with its
//! section `<id>.steps` and a row per step `<id>.step.<n>`.

use crate::automation::{Automation as _, Node, Role};
use crate::chip::Chip;
use crate::chip_list::ChipList;
use crate::form::{FormSection, InfoRow, SectionRow};
use crate::icon::{Glyph, IconName, Symbol};
use crate::interaction::OnHover;
use crate::metrics::{ACTIVITY_LEAD, ACTIVITY_ROW, READING_TEXT};
use crate::motion;
use crate::theme::{ActiveTheme as _, Colors};
use crate::tokens::{glyph, space};
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, Hsla, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div,
};
use std::rc::Rc;

/// Where a step of the plan stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepState {
    Done,
    Active,
    Pending,
}

impl StepState {
    pub const ALL: [StepState; 3] = [StepState::Done, StepState::Active, StepState::Pending];

    /// Its key in the automation tree and the control surface.
    pub fn key(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Active => "active",
            Self::Pending => "pending",
        }
    }

    pub fn symbol(self) -> Symbol {
        match self {
            Self::Done => Symbol::StepDone,
            Self::Active => Symbol::StepActive,
            Self::Pending => Symbol::StepPending,
        }
    }

    /// The ink of its mark and of its title (TRC-28).
    pub fn inks(self, colors: &Colors) -> (Hsla, Hsla) {
        match self {
            Self::Done => (colors.text_tertiary, colors.text_tertiary),
            Self::Active => (colors.text, colors.text),
            Self::Pending => (colors.text_tertiary, colors.text_secondary),
        }
    }

    /// Whether the step is still to do.
    pub fn is_open(self) -> bool {
        self != Self::Done
    }
}

/// One step of the plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub title: SharedString,
    pub state: StepState,
}

impl Step {
    pub fn new(title: impl Into<SharedString>, state: StepState) -> Self {
        Self {
            title: title.into(),
            state,
        }
    }
}

/// "2 of 5 done".
pub fn progress(steps: &[Step]) -> String {
    let done = steps.iter().filter(|step| !step.state.is_open()).count();
    format!("{done} of {} done", steps.len())
}

/// A step's mark, crossfading from its last state. See the module
/// documentation. `id` keys its motion: the same step keeps the same id.
#[derive(IntoElement)]
pub struct StepMark {
    id: SharedString,
    state: StepState,
}

impl StepMark {
    pub fn new(id: impl Into<SharedString>, state: StepState) -> Self {
        Self {
            id: id.into(),
            state,
        }
    }
}

impl RenderOnce for StepMark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let key = ElementId::Name(self.id.clone());
        let mut drawn: Vec<&str> = Vec::new();
        let marks = StepState::ALL.into_iter().filter_map(|state| {
            let share = transition(
                (key.clone(), state.key()),
                if state == self.state { 1. } else { 0. },
                motion::state_color(),
                window,
                cx,
            );
            // A mark faded out is not drawn.
            (share > 0.001).then(|| {
                drawn.push(state.key());
                let (ink, _) = state.inks(&colors);
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .opacity(share)
                    .child(Glyph::ROW.at(glyph::STEP).face(state.symbol(), ink))
            })
        });
        let marks: Vec<_> = marks.collect();
        // Named by the state it shows, valued by the marks drawn: two while
        // they crossfade.
        let node =
            Node::new(self.id, Role::Text, self.state.symbol().label()).value(drawn.join(","));
        div()
            .relative()
            .flex_none()
            .size(ACTIVITY_LEAD)
            .children(marks)
            .automation(node)
    }
}

/// The agent's plan in the transcript. See the module documentation.
#[derive(IntoElement)]
pub struct PlanRow {
    id: SharedString,
    steps: Vec<Step>,
}

impl PlanRow {
    /// `id` is the automation id; it also keys each step's motion.
    pub fn new(id: impl Into<SharedString>, steps: Vec<Step>) -> Self {
        Self {
            id: id.into(),
            steps,
        }
    }
}

impl RenderOnce for PlanRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let node = Node::new(self.id.clone(), Role::List, "Plan").value(progress(&self.steps));
        let lines = self.steps.into_iter().enumerate().map(|(index, step)| {
            let id = format!("{}.step.{}", self.id, index + 1);
            let (_, target) = step.state.inks(&colors);
            let ink = transition(
                (ElementId::Name(id.clone().into()), "ink"),
                target,
                motion::state_color(),
                window,
                cx,
            );
            let node =
                Node::new(id.clone(), Role::Text, step.title.clone()).value(step.state.key());
            div()
                .flex()
                .items_center()
                .gap(space::MD)
                .min_h(ACTIVITY_ROW)
                .child(StepMark::new(format!("{id}.mark"), step.state))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(READING_TEXT.0)
                        .line_height(READING_TEXT.1)
                        .text_color(ink)
                        .child(step.title),
                )
                .automation(node)
        });
        div()
            .flex()
            .flex_col()
            .children(lines.collect::<Vec<_>>())
            .automation(node)
    }
}

/// The chip's accessible name (CHP-12, adapted to the plan): "Plan, 1 open
/// step", "Plan, 3 open steps", "Plan, every step done".
pub fn chip_name(open: usize) -> String {
    match open {
        0 => "Plan, every step done".into(),
        1 => "Plan, 1 open step".into(),
        count => format!("Plan, {count} open steps"),
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The plan chip of the composer row. See the module documentation.
#[derive(IntoElement)]
pub struct PlanChip {
    id: SharedString,
    open: usize,
    expanded: bool,
    command: Option<SharedString>,
    on_click: Option<ClickHandler>,
    on_hover: Option<OnHover>,
}

impl PlanChip {
    /// `id` is the automation id; `open` the steps not done yet.
    pub fn new(id: impl Into<SharedString>, open: usize) -> Self {
        Self {
            id: id.into(),
            open,
            expanded: false,
            command: None,
            on_click: None,
            on_hover: None,
        }
    }

    /// Its list is open.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Hears the pointer enter and leave it (`Chip::on_hover`).
    pub fn on_hover(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_hover = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for PlanChip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let ink = cx.theme().colors.text_secondary;
        let name = chip_name(self.open);
        Chip::new(self.id, name.clone())
            .lead(Glyph::CHIP.icon(IconName::ListChecks, ink))
            .label((self.open > 0).then(|| self.open.to_string()))
            .ink(ink)
            .value(self.open.to_string())
            .description(Some(name))
            .expanded(self.expanded)
            .when_some(self.command, |chip, command| chip.command(command))
            .handler(self.on_click)
            .on_hover(self.on_hover)
    }
}

/// The plan chip's list. See the module documentation.
#[derive(IntoElement)]
pub struct PlanList {
    id: SharedString,
    steps: Vec<Step>,
}

impl PlanList {
    /// `id` is the popover's automation id.
    pub fn new(id: impl Into<SharedString>, steps: Vec<Step>) -> Self {
        Self {
            id: id.into(),
            steps,
        }
    }
}

impl RenderOnce for PlanList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let rows: Vec<SectionRow> = self
            .steps
            .into_iter()
            .enumerate()
            .map(|(index, step)| {
                let id = format!("{}.step.{}", self.id, index + 1);
                InfoRow::new(id.clone(), step.title, step.state.symbol().label())
                    .leading(StepMark::new(format!("{id}.mark"), step.state))
                    .into()
            })
            .collect();
        let mut list = ChipList::new(self.id.clone(), "Plan");
        if !rows.is_empty() {
            list = list.section(
                FormSection::new(format!("{}.steps", self.id), "Plan")
                    .titled()
                    .rows(rows),
            );
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chip_is_named_by_its_open_steps() {
        assert_eq!(chip_name(0), "Plan, every step done");
        assert_eq!(chip_name(1), "Plan, 1 open step");
        assert_eq!(chip_name(4), "Plan, 4 open steps");
    }

    #[test]
    fn the_progress_counts_the_done_steps() {
        let steps = [
            Step::new("a", StepState::Done),
            Step::new("b", StepState::Active),
            Step::new("c", StepState::Pending),
        ];
        assert_eq!(progress(&steps), "1 of 3 done");
        assert!(StepState::Active.is_open() && !StepState::Done.is_open());
    }

    #[test]
    fn each_state_has_the_reference_inks() {
        for colors in [Colors::dark(), Colors::light()] {
            assert_eq!(
                StepState::Done.inks(&colors),
                (colors.text_tertiary, colors.text_tertiary)
            );
            assert_eq!(StepState::Active.inks(&colors), (colors.text, colors.text));
            assert_eq!(
                StepState::Pending.inks(&colors),
                (colors.text_tertiary, colors.text_secondary)
            );
        }
    }
}
