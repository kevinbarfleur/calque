//! Gallery section: the working mark.
//!
//! Every activity in every place side by side, then a working line whose
//! activity steps through the four states on each press, to see the colour
//! fade between them and the breath join the shared beat. Every mark in the
//! grid breathes in step. Reduced motion is switched in the motion section;
//! a mark also rests while the gallery window is in the background. Every
//! mark is an automation node `gallery.working_mark.<place>.<activity>`; the
//! live one is `gallery.working_mark.demo`.

use crate::Button;
use crate::automation::{Automation as _, Node, Role};
use crate::theme::ActiveTheme as _;
use crate::tokens::{space, text};
use crate::working_mark::{Activity, Place, WorkingMark};
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight, IntoElement,
    ParentElement as _, Pixels, Render, Styled as _, Window, div, px,
};

/// The width of a column of the grid. A gallery measure, not a token.
const COLUMN: Pixels = px(128.);

pub struct WorkingMarkSection {
    demo: Activity,
}

impl WorkingMarkSection {
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            demo: Activity::Working,
        })
    }
}

/// The state after `activity`, in the order of [`Activity::ALL`].
fn next(activity: Activity) -> Activity {
    let index = Activity::ALL
        .iter()
        .position(|candidate| *candidate == activity)
        .unwrap_or_default();
    Activity::ALL[(index + 1) % Activity::ALL.len()]
}

fn cell(cx: &App) -> Div {
    div()
        .w(COLUMN)
        .flex()
        .items_center()
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .text_color(cx.theme().colors.text_tertiary)
}

impl WorkingMarkSection {
    fn grid(&self, cx: &App) -> Div {
        let header = div()
            .flex()
            .child(cell(cx))
            .children(Activity::ALL.map(|activity| {
                cell(cx)
                    .font_weight(FontWeight::MEDIUM)
                    .child(activity.name())
            }));
        let rows = Place::ALL.map(|place| {
            div()
                .flex()
                .items_center()
                .child(cell(cx).child(place.name()))
                .children(Activity::ALL.map(|activity| {
                    cell(cx).child(
                        WorkingMark::new(
                            format!("gallery.working_mark.{}.{}", place.key(), activity.key()),
                            activity,
                        )
                        .place(place),
                    )
                }))
        });
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(header)
            .children(rows)
    }

    fn demo(&self, cx: &mut Context<Self>) -> Div {
        let colors = cx.theme().colors;
        div()
            .flex()
            .items_center()
            .gap(space::LG)
            .child(
                Button::new("gallery.working_mark.next", "Next state").on_click(cx.listener(
                    |section, _: &ClickEvent, _, cx| {
                        section.demo = next(section.demo);
                        cx.notify();
                    },
                )),
            )
            // As the working line under the transcript draws it.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::MD)
                    .text_size(text::SMALL.0)
                    .text_color(colors.text_secondary)
                    .child(
                        WorkingMark::new("gallery.working_mark.demo", self.demo).place(Place::Line),
                    )
                    .child(self.demo.name()),
            )
    }
}

impl Render for WorkingMarkSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(space::XL)
            .child(self.grid(cx))
            .child(self.demo(cx))
            .automation(Node::new(
                "gallery.working_mark",
                Role::Region,
                "Working mark",
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{Harness, Options};
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn the_section_shows_every_mark_and_steps_the_live_one(cx: &mut TestAppContext) {
        let mut ui = Harness::mount(cx, Options::default(), |_, cx| WorkingMarkSection::new(cx));
        let tree = ui.frame();
        tree.assert_no_conflicts();
        assert_eq!(
            tree.expect("gallery.working_mark").label.as_ref(),
            "Working mark"
        );
        for place in Place::ALL {
            for activity in Activity::ALL {
                let id = format!("gallery.working_mark.{}.{}", place.key(), activity.key());
                let node = tree.expect(&id);
                assert_eq!(node.role, Role::Status);
                assert_eq!(node.value.as_deref(), Some(activity.key()));
                assert_eq!(node.parent.as_deref(), Some("gallery.working_mark"));
            }
        }
        for expected in [
            Activity::Waiting,
            Activity::Idle,
            Activity::Failed,
            Activity::Working,
        ] {
            ui.click("gallery.working_mark.next");
            let demo = ui.find("gallery.working_mark.demo");
            assert_eq!(demo.label.as_ref(), expected.name());
            assert_eq!(demo.states.busy, expected.is_busy());
        }
    }

    #[test]
    fn the_demo_steps_through_every_state_and_comes_back() {
        let mut activity = Activity::Working;
        let mut seen = Vec::new();
        for _ in 0..Activity::ALL.len() {
            seen.push(activity);
            activity = next(activity);
        }
        assert_eq!(seen, Activity::ALL);
        assert_eq!(activity, Activity::Working);
    }
}
