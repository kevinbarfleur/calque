//! Gallery section: the disclosure.
//!
//! The mark folded and open, then the section's header in every state
//! (rest with its summary, hover, pressed, focus visible, expanded,
//! disabled), then a live section that folds two rows on the pointer and the
//! keyboard, to see the mark turn and the body open on the reveal. Reduced
//! motion is switched in the motion section. Every part is an automation node
//! `gallery.disclosure.<part>`.

use crate::automation::{Automation as _, Node, Role};
use crate::disclosure::{Disclosure, DisclosureMark};
use crate::interaction::Interaction;
use crate::list_row::ListRow;
use crate::theme::ActiveTheme as _;
use crate::tokens::{space, text};
use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, FontWeight, IntoElement, ParentElement as _,
    Pixels, Render, Styled as _, Window, div, px,
};

/// The width of a column of the section. A gallery measure, not a token.
const COLUMN: Pixels = px(280.);

pub struct DisclosureSection {
    expanded: bool,
}

impl DisclosureSection {
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { expanded: false })
    }
}

fn caption(label: &'static str, cx: &App) -> Div {
    div()
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().colors.text_tertiary)
        .child(label)
}

fn column(label: &'static str, cx: &App) -> Div {
    div()
        .w(COLUMN)
        .flex_none()
        .flex()
        .flex_col()
        .gap(space::XS)
        .child(caption(label, cx))
}

fn state(key: &str) -> Disclosure {
    Disclosure::new(format!("gallery.disclosure.state.{key}"), "Advanced")
        .summary("Automatic, 3 retries")
}

fn rows(key: &str) -> [ListRow; 2] {
    [
        ListRow::new(format!("gallery.disclosure.{key}.retries"), "Retries").trailing("3"),
        ListRow::new(format!("gallery.disclosure.{key}.timeout"), "Timeout").trailing("30 s"),
    ]
}

impl DisclosureSection {
    fn marks(&self, cx: &App) -> Div {
        let mark = |label: &'static str, expanded: bool| {
            div()
                .flex()
                .items_center()
                .gap(space::SM)
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(cx.theme().colors.text_secondary)
                .child(DisclosureMark::new(label, expanded))
                .child(label)
        };
        column("Mark", cx).child(
            div()
                .flex()
                .gap(space::XL)
                .child(mark("Folded", false))
                .child(mark("Open", true))
                .automation(Node::new(
                    "gallery.disclosure.marks",
                    Role::Region,
                    "Disclosure marks",
                )),
        )
    }

    fn states(&self, cx: &App) -> Div {
        column("States", cx)
            .child(state("rest"))
            .child(state("hover").preview(Interaction::HOVERED))
            .child(state("pressed").preview(Interaction::PRESSED))
            .child(state("focus").preview_focus())
            .child(
                state("expanded")
                    .expanded(true)
                    .children(rows("state.expanded")),
            )
            .child(state("disabled").disabled(true))
    }

    fn live(&self, cx: &mut Context<Self>) -> Div {
        let this = cx.entity();
        column("Live: click, Enter, Space, Right, Left", cx).child(
            Disclosure::new("gallery.disclosure.live", "Advanced")
                .summary("Automatic, 3 retries")
                .expanded(self.expanded)
                .on_toggle(move |open, _, cx| {
                    this.update(cx, |section, cx| {
                        section.expanded = open;
                        cx.notify();
                    })
                })
                .children(rows("live")),
        )
    }
}

impl Render for DisclosureSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(space::XXL)
            .child(self.marks(cx))
            .child(self.states(cx))
            .child(self.live(cx))
            .automation(Node::new("gallery.disclosure", Role::Region, "Disclosure"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{Harness, Options};
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn the_section_shows_every_state_and_folds_the_live_one(cx: &mut TestAppContext) {
        let mut ui = Harness::mount(cx, Options::default(), |_, cx| DisclosureSection::new(cx));
        let tree = ui.frame();
        tree.assert_no_conflicts();
        assert_eq!(tree.unlabeled().count(), 0);
        assert!(tree.contains("gallery.disclosure.marks"));
        let node = |key: &str| tree.expect(&format!("gallery.disclosure.state.{key}"));
        assert!(!node("rest").states.expanded);
        assert_eq!(
            node("rest").description.as_deref(),
            Some("Automatic, 3 retries")
        );
        assert!(node("hover").states.hovered);
        assert!(node("pressed").states.pressed);
        assert!(node("focus").states.focus_visible);
        assert!(node("expanded").states.expanded);
        assert!(tree.contains("gallery.disclosure.state.expanded.body"));
        assert!(node("disabled").states.disabled);

        assert!(!tree.contains("gallery.disclosure.live.body"));
        ui.click("gallery.disclosure.live");
        ui.advance(std::time::Duration::from_secs(1));
        let tree = ui.frame();
        assert!(tree.expect("gallery.disclosure.live").states.expanded);
        assert!(tree.contains("gallery.disclosure.live.retries"));
    }
}
