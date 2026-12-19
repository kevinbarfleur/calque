//! Gallery section: toasts and the undo pill, live.
//!
//! - One button per toast kind, an error with its detail, a toast with an
//!   action, one that opens when pressed, a sticky one, and five at once to
//!   show the limit of four.
//! - A stand-in composer with "Delete item", which shows the undo pill over
//!   it; Undo brings the item back, and the timeout makes the deletion
//!   final. "Answer not sent" shows a pill with two actions.
//! - The last event of each, as the control surface would stream it.
//!
//! Every part is an automation node `gallery.toast.<part>`. The motion
//! section's switch compares full and reduced motion. In a window whose root
//! draws the toasts and the pill ([`ToastSection::hosted`]) the section
//! draws neither; otherwise it draws both itself.

use crate::automation::{Automation as _, Node, Role};
use crate::overlay::Anchor;
use crate::theme::ActiveTheme as _;
use crate::toast::{self, STRONG_DWELL, Toast, ToastEvent, ToastStack, Toasts};
use crate::tokens::{radius, space, text};
use crate::undo_pill::{self, PillAction, PillEnd, PillEvent, Pills, UndoPill, UndoPillHost};
use crate::{Button, ButtonVariant, ControlSize};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight, ParentElement as _, Pixels,
    Render, Styled as _, Subscription, Window, div, px,
};

/// The width of a row's label. A gallery measure, not a token.
const LABEL: Pixels = px(120.);
/// The stand-in composer. A gallery measure.
const COMPOSER: (Pixels, Pixels) = (px(420.), px(90.));
/// The empty room above the stand-in composer, where the pill stands as it
/// would over a chat's transcript: a pill with an action (38) and its 10 px
/// lift, with room to spare. A gallery measure.
const TRANSCRIPT: Pixels = px(64.);

/// The stand-in item the undo pill deletes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Here,
    /// Deleted, and the pill still offers to undo it.
    Deleted,
    /// The pill ended without an undo: the deletion is final.
    Gone,
}

pub struct ToastSection {
    composer: Anchor,
    /// Whether the section draws the toast stack and the pill host, for a
    /// window whose root draws neither.
    hosts: bool,
    item: Item,
    last_toast: Option<String>,
    last_pill: Option<String>,
    _events: [Subscription; 2],
}

impl ToastSection {
    /// The section with its own toast stack and pill host, for a window
    /// whose root draws neither.
    pub fn new(cx: &mut App) -> Entity<Self> {
        Self::build(true, cx)
    }

    /// The section for a window whose root draws the toasts and the pill:
    /// its host stands the pill over [`ToastSection::composer`].
    pub fn hosted(cx: &mut App) -> Entity<Self> {
        Self::build(false, cx)
    }

    /// The stand-in composer the pill stands over.
    pub fn composer(&self) -> &Anchor {
        &self.composer
    }

    fn build(hosts: bool, cx: &mut App) -> Entity<Self> {
        let (toasts, pills) = (Toasts::global(cx), Pills::global(cx));
        cx.new(|cx: &mut Context<Self>| Self {
            composer: Anchor::new(),
            hosts,
            item: Item::Here,
            last_toast: None,
            last_pill: None,
            _events: [
                cx.subscribe(&toasts, |section: &mut Self, _, event: &ToastEvent, cx| {
                    section.last_toast = serde_json::to_string(event).ok();
                    cx.notify();
                }),
                cx.subscribe(&pills, |section: &mut Self, _, event: &PillEvent, cx| {
                    section.last_pill = serde_json::to_string(event).ok();
                    cx.notify();
                }),
            ],
        })
    }
}

fn row(label: &'static str, cx: &App) -> Div {
    div().flex().items_center().gap(space::LG).child(
        div()
            .w(LABEL)
            .flex_none()
            .text_size(text::SMALL.0)
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().colors.text_tertiary)
            .child(label),
    )
}

/// A button that raises `toast` when pressed.
fn raise(key: &'static str, label: &'static str, toast: impl Fn() -> Toast + 'static) -> Button {
    Button::new(format!("gallery.toast.{key}"), label)
        .size(ControlSize::Small)
        .on_click(move |_: &ClickEvent, _, cx| {
            toast::show(toast(), cx);
        })
}

impl ToastSection {
    fn kinds(&self, cx: &App) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(
                row("Kinds", cx).child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(space::XS)
                        .child(raise("plain", "Plain", || Toast::new("Moment marked")))
                        .child(raise("info", "Information", || {
                            Toast::info("Connected to the agent server")
                                .caption("from the local registration")
                        }))
                        .child(raise("success", "Success", || {
                            Toast::success("Copied to the clipboard")
                        }))
                        .child(raise("warning", "Warning", || {
                            Toast::warning("Fix the build needs your approval")
                                .description("The agent wants to run a command.")
                                .caption("from Fix the build")
                                .dwell(STRONG_DWELL)
                                .action("Open", |_, _| {})
                        }))
                        .child(raise("error", "Error", || {
                            Toast::error("Could not set the model")
                                .description("The server answered 503: the provider is busy.")
                        })),
                ),
            )
            .child(
                row("Behaviours", cx).child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(space::XS)
                        .child(raise("pressable", "Opens when pressed", || {
                            Toast::success("Fix the build finished").on_press(|_, _| {})
                        }))
                        .child(raise("sticky", "Sticky", || {
                            Toast::info("Stays until closed").sticky()
                        }))
                        .child(raise("replace", "Same id twice", || {
                            Toast::success("Copied").id("gallery-copy")
                        }))
                        .child(
                            Button::new("gallery.toast.five", "Five at once")
                                .size(ControlSize::Small)
                                .on_click(|_: &ClickEvent, _, cx| {
                                    for index in 1..=5 {
                                        toast::show(Toast::new(format!("Toast {index} of 5")), cx);
                                    }
                                }),
                        ),
                ),
            )
    }

    fn pill(&self, cx: &mut Context<Self>) -> Div {
        let colors = cx.theme().colors;
        let item = match self.item {
            Item::Here => "The item is here",
            Item::Deleted => "The item is deleted; Undo brings it back",
            Item::Gone => "The deletion is final",
        };
        let delete = {
            let this = cx.entity().downgrade();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                let set = |item: Item| {
                    let this = this.clone();
                    move |cx: &mut App| {
                        this.update(cx, |section, cx| {
                            section.item = item;
                            cx.notify();
                        })
                        .ok();
                    }
                };
                set(Item::Deleted)(cx);
                let (restore, finish) = (set(Item::Here), set(Item::Gone));
                undo_pill::show(
                    UndoPill::new("Item deleted")
                        .undo(move |_, cx| restore(cx))
                        .on_end(move |end, cx| {
                            if end != PillEnd::Action {
                                finish(cx);
                            }
                        }),
                    cx,
                );
            }
        };
        let buttons = div()
            .flex()
            .gap(space::XS)
            .child(
                Button::new("gallery.toast.delete", "Delete item")
                    .variant(ButtonVariant::Destructive)
                    .size(ControlSize::Small)
                    .disabled(self.item == Item::Deleted)
                    .on_click(delete),
            )
            .child(
                Button::new("gallery.toast.unsent", "Answer not sent")
                    .size(ControlSize::Small)
                    .on_click(|_: &ClickEvent, _, cx| {
                        undo_pill::show(
                            UndoPill::new("Answer not sent")
                                .action(PillAction::new("Retry", |_, _| {}))
                                .action(PillAction::new("Open", |_, _| {}))
                                .dwell(std::time::Duration::from_secs(6)),
                            cx,
                        );
                    }),
            );
        // The pill stands over the composer, as over a chat's transcript:
        // the room above it stays empty so the pill covers no control, and
        // the buttons that raise it sit under the composer.
        row("Undo pill", cx).child(
            div()
                .flex()
                .flex_col()
                .gap(space::MD)
                .child(div().h(TRANSCRIPT))
                // Measured around the card, so its edge counts: the pill
                // stands 10 px above it.
                .child(
                    self.composer.track(
                        div()
                            .w(COMPOSER.0)
                            .h(COMPOSER.1)
                            .rounded(radius::DIALOG)
                            .border_1()
                            .border_color(colors.hairline())
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(text::SMALL.0)
                            .text_color(colors.text_secondary)
                            .child(div().child(item).automation(Node::new(
                                "gallery.toast.item",
                                Role::Status,
                                item,
                            )))
                            .automation(Node::new(
                                "gallery.toast.composer",
                                Role::Region,
                                "Stand-in composer",
                            )),
                    ),
                )
                .child(buttons),
        )
    }
}

impl Render for ToastSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl gpui_kit::IntoElement {
        let line = |id: &'static str, label: &'static str, last: &Option<String>, cx: &App| {
            let words = last
                .clone()
                .unwrap_or_else(|| format!("{label}: nothing yet"));
            div()
                .text_size(text::SMALL.0)
                .text_color(cx.theme().colors.text_secondary)
                .child(words.clone())
                .automation(Node::new(id, Role::Status, words))
        };

        div()
            .flex()
            .flex_col()
            .gap(space::XL)
            .child(self.kinds(cx))
            .child(self.pill(cx))
            .child(line(
                "gallery.toast.last-toast",
                "Toasts",
                &self.last_toast,
                cx,
            ))
            .child(line("gallery.toast.last-pill", "Pill", &self.last_pill, cx))
            .when(self.hosts, |section| {
                section
                    .child(ToastStack::new())
                    .child(UndoPillHost::new().over(&self.composer))
            })
            .automation(Node::new(
                "gallery.toast",
                Role::Region,
                "Toasts and the undo pill",
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{Harness, Options};
    use gpui_kit::TestAppContext;
    use std::time::Duration;

    fn mount(cx: &TestAppContext) -> Harness<ToastSection> {
        let mut ui = Harness::mount(cx, Options::default(), |_, cx| ToastSection::new(cx));
        let window = ui.window();
        ui.cx()
            .update_window(window, |_, window, _| window.activate_window())
            .unwrap();
        ui.frame();
        ui
    }

    #[gpui_kit::test]
    fn every_kind_raises_its_toast_and_the_stream_shows_it(cx: &mut TestAppContext) {
        let mut ui = mount(cx);
        let tree = ui.frame();
        tree.assert_no_conflicts();
        assert_eq!(
            tree.expect("gallery.toast").label.as_ref(),
            "Toasts and the undo pill"
        );
        for (key, kind) in [
            ("plain", "plain"),
            ("info", "info"),
            ("success", "success"),
            ("warning", "warning"),
        ] {
            ui.click(format!("gallery.toast.{key}").as_str());
            let tree = ui.frame();
            let newest = tree
                .nodes
                .iter()
                .find(|node| node.id.starts_with("toast.") && node.value.as_deref() == Some(kind));
            assert!(newest.is_some(), "{key}");
        }
        ui.click("gallery.toast.error");
        let last = ui.find("gallery.toast.last-toast");
        assert!(last.label.contains("\"kind\":\"error\""), "{}", last.label);
        ui.frame().assert_no_conflicts();
    }

    #[gpui_kit::test]
    fn the_pill_stands_over_the_composer_and_covers_no_control(cx: &mut TestAppContext) {
        let mut ui = mount(cx);
        ui.click("gallery.toast.unsent");
        ui.advance(Duration::from_millis(300));
        let tree = ui.frame();
        let pill = tree.expect("undo-pill").bounds;
        let composer = tree.expect("gallery.toast.composer").bounds;
        // 10 px above the composer's edge, centred on it.
        assert_eq!(pill.y + pill.height, composer.y - 10.);
        let centre = |bounds: &crate::automation::Rect| bounds.x + bounds.width / 2.;
        assert!((centre(&pill) - centre(&composer)).abs() < 1.);
        let overlaps = |a: &crate::automation::Rect, b: &crate::automation::Rect| {
            a.x < b.x + b.width
                && b.x < a.x + a.width
                && a.y < b.y + b.height
                && b.y < a.y + a.height
        };
        for node in tree
            .nodes
            .iter()
            .filter(|node| node.id.starts_with("gallery.toast.") && node.role.is_interactive())
        {
            assert!(
                !overlaps(&pill, &node.bounds),
                "the pill covers {}",
                node.id
            );
        }
    }

    #[gpui_kit::test]
    fn undo_brings_the_item_back_and_the_timeout_makes_it_final(cx: &mut TestAppContext) {
        let mut ui = mount(cx);
        ui.click("gallery.toast.delete");
        assert!(ui.find("gallery.toast.delete").states.disabled);
        ui.advance(Duration::from_millis(300));
        ui.click("undo-pill.undo");
        assert!(!ui.find("gallery.toast.delete").states.disabled);
        assert_eq!(
            ui.find("gallery.toast.item").label.as_ref(),
            "The item is here"
        );

        ui.click("gallery.toast.delete");
        ui.advance(crate::undo_pill::DWELL);
        let tree = ui.frame();
        assert!(!tree.contains("undo-pill"));
        assert!(
            tree.expect("gallery.toast.last-pill")
                .label
                .contains("\"reason\":\"timeout\"")
        );
        assert_eq!(
            tree.expect("gallery.toast.item").label.as_ref(),
            "The deletion is final"
        );
    }
}
