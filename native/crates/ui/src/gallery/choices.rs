//! Gallery section: segmented controls, switches and selects.
//!
//! - Segmented: a live control, one with a disabled segment, glyphs and a
//!   count badge, the same glyphs alone, an unanswered question, a stretched
//!   control, a track too narrow for its segments, and a disabled control.
//!   Tab enters each on its selection, the arrows, Home and End choose.
//! - Switch: off, on, hovered, disabled, and a live switch drawing its name.
//! - Select: a live select with subtitles and a disabled option, an
//!   unanswered one, a stretched one, a busy one, and the plain text of a
//!   single option and of a disabled select.
//!
//! Reduced motion is switched in the motion section. Every part is an
//! automation node `gallery.choices.<part>`; the last choice made is
//! `gallery.choices.last`.

use crate::automation::{Automation as _, Node, Role};
use crate::interaction::Interaction;
use crate::segmented::{Segment, Segmented};
use crate::select::{Select, SelectOption};
use crate::theme::ActiveTheme as _;
use crate::tokens::{space, text};
use crate::{Symbol, Toggle};
use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, FontWeight, IntoElement, ParentElement as _,
    Pixels, Render, SharedString, Styled as _, Window, div, px,
};

/// The width of a row's caption, of a stretched control and of a narrow
/// row. Gallery measures, not tokens.
const CAPTION: Pixels = px(128.);
const STRETCHED: Pixels = px(320.);
const NARROW: Pixels = px(180.);

pub struct ChoicesSection {
    view: usize,
    mode: usize,
    answer: Option<usize>,
    filter: usize,
    narrow: usize,
    notifications: bool,
    provider: SharedString,
    machine: Option<SharedString>,
    repository: SharedString,
    last: SharedString,
}

impl ChoicesSection {
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            view: 0,
            mode: 0,
            answer: None,
            filter: 0,
            narrow: 0,
            notifications: true,
            provider: "anthropic".into(),
            machine: None,
            repository: "hideout".into(),
            last: "Nothing chosen yet".into(),
        })
    }

    /// Records a choice, so the gallery shows it.
    fn chose(&mut self, what: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.last = format!("Last chosen: {}", what.into()).into();
        cx.notify();
    }
}

fn row(label: &'static str, cx: &App) -> Div {
    div().flex().items_center().gap(space::LG).child(
        div()
            .flex_none()
            .w(CAPTION)
            .text_size(text::SMALL.0)
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().colors.text_tertiary)
            .child(label),
    )
}

fn heading(title: &'static str, cx: &App) -> Div {
    div()
        .text_size(text::BODY.0)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().colors.text)
        .child(title)
}

/// A segment change handler that stores the index with `store`.
fn segment_change(
    this: &Entity<ChoicesSection>,
    store: fn(&mut ChoicesSection, usize),
    name: &'static str,
) -> impl Fn(usize, &mut Window, &mut App) + 'static {
    let this = this.downgrade();
    move |index, _, cx| {
        this.update(cx, |section, cx| {
            store(section, index);
            section.chose(format!("{name} {index}"), cx);
        })
        .ok();
    }
}

impl ChoicesSection {
    fn segmented(&self, cx: &mut Context<Self>) -> Div {
        let this = cx.entity();
        let tabs = || {
            [
                Segment::new("chat", "Chat").icon(Symbol::Chat),
                Segment::new("terminal", "Terminal").icon(Symbol::Terminal),
                Segment::new("changes", "Changes")
                    .icon(Symbol::Changes)
                    .badge(12),
            ]
        };
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(heading("Segmented control", cx))
            .child(
                row("Live", cx).child(
                    Segmented::new(
                        "gallery.choices.view",
                        "View",
                        [
                            ("list", "List"),
                            ("board", "Board"),
                            ("timeline", "Timeline"),
                        ],
                    )
                    .selected(self.view)
                    .on_change(segment_change(
                        &this,
                        |s, i| s.view = i,
                        "view",
                    )),
                ),
            )
            .child(
                row("Disabled segment", cx).child(
                    Segmented::new(
                        "gallery.choices.status",
                        "Status",
                        [
                            Segment::new("todo", "To do"),
                            Segment::new("blocked", "Blocked").disabled(true),
                            Segment::new("done", "Done"),
                        ],
                    )
                    .selected(self.mode)
                    .on_change(segment_change(
                        &this,
                        |s, i| s.mode = i,
                        "status",
                    )),
                ),
            )
            .child(
                row("Glyphs and a badge", cx).child(
                    Segmented::new("gallery.choices.tabs", "Pane view", tabs())
                        .selected(self.view.min(2))
                        .on_change(segment_change(&this, |s, i| s.view = i, "tab")),
                ),
            )
            .child(
                row("Glyphs alone", cx).child(
                    Segmented::new("gallery.choices.icons", "Pane view, compact", tabs())
                        .icons_only(true)
                        .selected(self.view.min(2))
                        .on_change(segment_change(&this, |s, i| s.view = i, "tab")),
                ),
            )
            .child(
                row("Unanswered", cx).child(
                    Segmented::new(
                        "gallery.choices.answer",
                        "Run the tests",
                        [("yes", "Yes"), ("no", "No")],
                    )
                    .selection(self.answer)
                    .on_change(segment_change(
                        &this,
                        |s, i| s.answer = Some(i),
                        "answer",
                    )),
                ),
            )
            .child(
                row("Stretched", cx).child(
                    div().w(STRETCHED).child(
                        Segmented::new(
                            "gallery.choices.filter",
                            "Filter tasks",
                            [
                                ("active", "Active"),
                                ("blocked", "Blocked"),
                                ("finished", "Finished"),
                            ],
                        )
                        .stretch(true)
                        .selected(self.filter)
                        .on_change(segment_change(
                            &this,
                            |s, i| s.filter = i,
                            "filter",
                        )),
                    ),
                ),
            )
            .child(
                row("Scrolling track", cx).child(
                    div().flex().w(NARROW).child(
                        Segmented::new(
                            "gallery.choices.narrow",
                            "Effort",
                            [
                                ("minimal", "Minimal"),
                                ("low", "Low"),
                                ("medium", "Medium"),
                                ("high", "High"),
                                ("maximum", "Maximum"),
                            ],
                        )
                        .selected(self.narrow)
                        .on_change(segment_change(
                            &this,
                            |s, i| s.narrow = i,
                            "effort",
                        )),
                    ),
                ),
            )
            .child(
                row("Disabled", cx).child(
                    Segmented::new(
                        "gallery.choices.locked",
                        "Locked view",
                        [("list", "List"), ("board", "Board")],
                    )
                    .disabled(true),
                ),
            )
    }

    fn switches(&self, cx: &mut Context<Self>) -> Div {
        let this = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(heading("Switch", cx))
            .child(
                row("States", cx)
                    .child(Toggle::new("gallery.choices.switch.off", "Off", false))
                    .child(Toggle::new("gallery.choices.switch.on", "On", true))
                    .child(
                        Toggle::new("gallery.choices.switch.hover", "Hovered", false)
                            .preview(Interaction::HOVERED),
                    )
                    .child(
                        Toggle::new("gallery.choices.switch.disabled", "Disabled", true)
                            .disabled(true),
                    ),
            )
            .child(
                row("Live, named", cx).child(
                    Toggle::new(
                        "gallery.choices.switch.live",
                        "Notifications",
                        self.notifications,
                    )
                    .show_label(true)
                    .on_change(move |on, _, cx| {
                        this.update(cx, |section, cx| {
                            section.notifications = on;
                            section.chose(format!("notifications {on}"), cx);
                        })
                        .ok();
                    }),
                ),
            )
    }

    fn selects(&self, cx: &mut Context<Self>) -> Div {
        let this = cx.entity().downgrade();
        let pick = |store: fn(&mut ChoicesSection, SharedString)| {
            let this = this.clone();
            move |key: &SharedString, _: &mut Window, cx: &mut App| {
                let key = key.clone();
                this.update(cx, |section, cx| {
                    store(section, key.clone());
                    section.chose(key, cx);
                })
                .ok();
            }
        };
        let providers = [
            SelectOption::new("anthropic", "Anthropic").subtitle("Signed in"),
            SelectOption::new("local", "Local models").subtitle("On this machine"),
            SelectOption::new("openai", "OpenAI").disabled("No key yet"),
            SelectOption::new("lab", "Lab"),
        ];
        let mut machine = Select::new(
            "gallery.choices.machine",
            "Machine",
            [("desk", "This machine"), ("studio", "Studio")],
        )
        .on_change(pick(|section, key| section.machine = Some(key)));
        if let Some(key) = &self.machine {
            machine = machine.selected(key.clone());
        }
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(heading("Select", cx))
            .child(
                row("Live", cx).child(
                    Select::new("gallery.choices.provider", "Provider", providers)
                        .selected(self.provider.clone())
                        .on_change(pick(|section, key| section.provider = key)),
                ),
            )
            .child(row("Unanswered", cx).child(machine))
            .child(
                row("Stretched", cx).child(
                    div().w(STRETCHED).child(
                        Select::new(
                            "gallery.choices.repository",
                            "Repository",
                            [
                                ("hideout", "hideout"),
                                ("agent-config", "agent-config"),
                                ("suivre", "suivre"),
                            ],
                        )
                        .stretch(true)
                        .selected(self.repository.clone())
                        .on_change(pick(|section, key| section.repository = key)),
                    ),
                ),
            )
            .child(
                row("Busy", cx).child(
                    Select::new(
                        "gallery.choices.loading",
                        "Model",
                        [("fast", "Fast"), ("deep", "Deep")],
                    )
                    .selected("fast")
                    .busy(true),
                ),
            )
            .child(
                row("One option", cx).child(
                    Select::new("gallery.choices.single", "Checkout", [("main", "main")])
                        .selected("main"),
                ),
            )
            .child(
                row("Disabled", cx).child(
                    Select::new(
                        "gallery.choices.locked_select",
                        "Theme",
                        [("system", "System"), ("dark", "Dark")],
                    )
                    .selected("system")
                    .disabled(true),
                ),
            )
    }
}

impl Render for ChoicesSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let last = self.last.clone();
        div()
            .flex()
            .flex_col()
            .gap(space::XXL)
            .child(self.segmented(cx))
            .child(self.switches(cx))
            .child(self.selects(cx))
            .child(
                div()
                    .text_size(text::SMALL.0)
                    .text_color(cx.theme().colors.text_secondary)
                    .child(last.clone())
                    .automation(Node::new("gallery.choices.last", Role::Status, last)),
            )
            .automation(Node::new(
                "gallery.choices",
                Role::Region,
                "Segmented controls, switches and selects",
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::ChoicesSection;
    use crate::testkit::{Harness, Options};
    use gpui_kit::TestAppContext;

    #[gpui_kit::test]
    fn every_part_is_named_and_the_live_ones_answer(cx: &mut TestAppContext) {
        let mut ui = Harness::mount(cx, Options::new(1000., 1200.), |_, cx| {
            ChoicesSection::new(cx)
        });
        let tree = ui.frame();
        tree.assert_no_conflicts();
        assert_eq!(tree.unlabeled().count(), 0);
        for id in [
            "gallery.choices.view",
            "gallery.choices.status.blocked",
            "gallery.choices.tabs.changes",
            "gallery.choices.icons.chat",
            "gallery.choices.answer",
            "gallery.choices.filter",
            "gallery.choices.narrow",
            "gallery.choices.locked",
            "gallery.choices.switch.live",
            "gallery.choices.provider",
            "gallery.choices.machine",
            "gallery.choices.repository",
            "gallery.choices.loading",
            "gallery.choices.single",
            "gallery.choices.locked_select",
        ] {
            assert!(tree.contains(id), "no node `{id}`");
        }
        assert_eq!(tree.expect("gallery.choices.answer").value, None);
        ui.click("gallery.choices.view.board");
        assert!(ui.find("gallery.choices.view.board").states.selected);
        ui.click("gallery.choices.switch.live");
        assert!(!ui.find("gallery.choices.switch.live").states.checked);
        ui.click("gallery.choices.provider");
        ui.frame();
        ui.click("gallery.choices.provider.menu.item.lab");
        assert_eq!(
            ui.find("gallery.choices.provider").value.as_deref(),
            Some("Lab")
        );
        assert_eq!(ui.find("gallery.choices.last").label, "Last chosen: lab");
    }
}
