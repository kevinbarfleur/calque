//! Gallery section: menus and popovers, live.
//!
//! - A menu with every kind of entry: actions with a shortcut, a checkable
//!   group under a section title, an entry disabled with its reason, a
//!   submenu and a destructive entry.
//! - A long menu capped in height, which scrolls with a fade on the edge
//!   that has more.
//! - A context menu, opened with a right click under the pointer.
//! - Two chips sharing one popover, which glides from one to the other.
//!
//! Every part is an automation node `gallery.overlay.<part>`. The motion
//! section's switch compares full and reduced motion.

use crate::automation::{Automation as _, Node, Role};
use crate::menu::{Action, ContextArea, Menu, MenuItem, Submenu};
use crate::overlay::{Anchor, Dismiss, Placement, Side};
use crate::popover::Popover;
use crate::theme::ActiveTheme as _;
use crate::tokens::{radius, space, text};
use crate::{Button, ButtonVariant, ControlSize};
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight, IntoElement as _,
    ParentElement as _, Pixels, Render, Styled as _, Window, div, px,
};

/// The width of a row's label. A gallery measure, not a token.
const LABEL: Pixels = px(120.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Open {
    Actions,
    Long,
    Context,
}

pub struct OverlaySection {
    open: Option<Open>,
    chip: Option<usize>,
    compact: bool,
    last: Option<&'static str>,
    actions: Anchor,
    long: Anchor,
    context: Anchor,
    chips: [Anchor; 2],
}

impl OverlaySection {
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            open: None,
            chip: None,
            compact: true,
            last: None,
            actions: Anchor::new(),
            long: Anchor::new(),
            context: Anchor::new(),
            chips: [Anchor::new(), Anchor::new()],
        })
    }
}

fn row(label: &'static str, cx: &App) -> Div {
    div().flex().items_center().gap(space::LG).child(
        div()
            .w(LABEL)
            .text_size(text::SMALL.0)
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().colors.text_tertiary)
            .child(label),
    )
}

impl OverlaySection {
    /// Records what an entry did, so the gallery shows it.
    fn did(
        &self,
        what: &'static str,
        cx: &mut Context<Self>,
    ) -> impl Fn(&mut Window, &mut App) + use<> {
        let this = cx.entity().downgrade();
        move |_, cx| {
            this.update(cx, |section, cx| {
                section.last = Some(what);
                if what == "compact" || what == "roomy" {
                    section.compact = what == "compact";
                }
                cx.notify();
            })
            .ok();
        }
    }

    fn actions(&self, cx: &mut Context<Self>) -> Vec<MenuItem> {
        vec![
            Action::new("open", "Open")
                .shortcut(Some("Ctrl+O".into()))
                .on_select(self.did("open", cx))
                .into(),
            Action::new("rename", "Rename")
                .subtitle("Change the title shown in the list")
                .on_select(self.did("rename", cx))
                .into(),
            Action::new("archive", "Archive")
                .disabled("The server has no archive yet")
                .into(),
            MenuItem::section(
                "density",
                Some("Density".into()),
                vec![
                    Action::new("compact", "Compact")
                        .checked(self.compact)
                        .on_select(self.did("compact", cx))
                        .into(),
                    Action::new("roomy", "Roomy")
                        .checked(!self.compact)
                        .on_select(self.did("roomy", cx))
                        .into(),
                ],
            ),
            MenuItem::section(
                "move",
                None,
                vec![
                    Submenu::new(
                        "move",
                        "Move to",
                        vec![
                            Action::new("left", "Left pane")
                                .on_select(self.did("left", cx))
                                .into(),
                            Action::new("right", "Right pane")
                                .on_select(self.did("right", cx))
                                .into(),
                        ],
                    )
                    .into(),
                ],
            ),
            MenuItem::separator(),
            Action::new("delete", "Delete")
                .destructive()
                .on_select(self.did("delete", cx))
                .into(),
        ]
    }

    fn close(&self, cx: &mut Context<Self>) -> impl Fn(&Dismiss, &mut Window, &mut App) + use<> {
        let this = cx.entity().downgrade();
        move |_, _, cx| {
            this.update(cx, |section, cx| {
                section.open = None;
                cx.notify();
            })
            .ok();
        }
    }

    fn toggle(
        &self,
        open: Open,
        cx: &mut Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + use<> {
        let this = cx.entity().downgrade();
        move |_, _, cx| {
            this.update(cx, |section, cx| {
                section.open = (section.open != Some(open)).then_some(open);
                cx.notify();
            })
            .ok();
        }
    }

    fn menus(&self, cx: &mut Context<Self>) -> Div {
        let menu = Menu::new("gallery.overlay.menu")
            .open(self.open.is_some())
            .on_close(self.close(cx));
        let menu = match self.open {
            Some(Open::Actions) => menu
                .content("gallery.overlay.menu.actions", "Actions", self.actions(cx))
                .anchor(&self.actions)
                .trigger("gallery.overlay.actions"),
            Some(Open::Long) => menu
                .content(
                    "gallery.overlay.menu.long",
                    "Many entries",
                    (1..=60)
                        .map(|index| {
                            Action::new(format!("entry{index}"), format!("Entry {index}")).into()
                        })
                        .collect(),
                )
                .anchor(&self.long)
                .max_height(px(240.))
                .trigger("gallery.overlay.long"),
            Some(Open::Context) => menu
                .content("gallery.overlay.menu.context", "Context", self.actions(cx))
                .anchor(&self.context),
            None => menu,
        };
        let open = self.open;
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(
                row("Menu", cx).child(
                    self.actions.track(
                        Button::new("gallery.overlay.actions", "Actions")
                            .expanded(open == Some(Open::Actions))
                            .on_click(self.toggle(Open::Actions, cx)),
                    ),
                ),
            )
            .child(
                row("Long menu", cx).child(
                    self.long.track(
                        Button::new("gallery.overlay.long", "Sixty entries")
                            .expanded(open == Some(Open::Long))
                            .on_click(self.toggle(Open::Long, cx)),
                    ),
                ),
            )
            .child(
                row("Context menu", cx).child(
                    ContextArea::new(
                        "gallery.overlay.context",
                        "Right-click area",
                        &self.context,
                        div()
                            .w(px(240.))
                            .h(ControlSize::XLarge.height())
                            .rounded(radius::CARD)
                            .border_1()
                            .border_color(cx.theme().colors.hairline())
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(text::SMALL.0)
                            .text_color(cx.theme().colors.text_secondary)
                            .child("Right-click here"),
                    )
                    .on_open({
                        let this = cx.entity().downgrade();
                        move |_, cx| {
                            this.update(cx, |section, cx| {
                                section.open = Some(Open::Context);
                                cx.notify();
                            })
                            .ok();
                        }
                    }),
                ),
            )
            .child(menu)
    }

    fn chips(&self, cx: &mut Context<Self>) -> Div {
        const NAMES: [(&str, &str); 2] = [("tasks", "Tasks"), ("files", "Files")];
        let chip = |index: usize, cx: &mut Context<Self>| {
            let (key, name) = NAMES[index];
            self.chips[index].track(
                Button::new(format!("gallery.overlay.chip.{key}"), name)
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .expanded(self.chip == Some(index))
                    .on_click(cx.listener(move |section, _: &ClickEvent, _, cx| {
                        section.chip = (section.chip != Some(index)).then_some(index);
                        cx.notify();
                    })),
            )
        };
        let (first, second) = (chip(0, cx), chip(1, cx));
        let mut popover = Popover::new("gallery.overlay.popover")
            .open(self.chip.is_some())
            .placement(Placement::new(Side::Bottom))
            .on_close(cx.listener(|section, _: &Dismiss, _, cx| {
                section.chip = None;
                cx.notify();
            }));
        if let Some(index) = self.chip {
            let (key, name) = NAMES[index];
            let colors = cx.theme().colors;
            popover = popover
                .anchor(&self.chips[index])
                .trigger(format!("gallery.overlay.chip.{key}"))
                .content(
                    format!("gallery.overlay.popover.{key}"),
                    name,
                    move |_, _| {
                        let lines: &[&str] = if index == 0 {
                            &[
                                "Read the build log",
                                "Fix the failing test",
                                "Open a pull request",
                            ]
                        } else {
                            &["main.rs"]
                        };
                        div()
                            .p(space::MD)
                            .flex()
                            .flex_col()
                            .gap(space::XS)
                            .text_size(text::BODY.0)
                            .text_color(colors.text)
                            .children(lines.iter().map(|line| div().child(*line)))
                            .into_any_element()
                    },
                );
        }
        row("Shared popover", cx)
            .child(div().flex().gap(space::XS).child(first).child(second))
            .child(popover)
    }
}

impl Render for OverlaySection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl gpui_kit::IntoElement {
        let last = self.last.map_or("Nothing chosen yet".to_string(), |what| {
            format!("Last chosen: {what}")
        });
        div()
            .flex()
            .flex_col()
            .gap(space::XL)
            .child(self.menus(cx))
            .child(self.chips(cx))
            .child(
                div()
                    .text_size(text::SMALL.0)
                    .text_color(cx.theme().colors.text_secondary)
                    .child(last.clone())
                    .automation(Node::new("gallery.overlay.last", Role::Status, last)),
            )
            .automation(Node::new(
                "gallery.overlay",
                Role::Region,
                "Menus and popovers",
            ))
    }
}
