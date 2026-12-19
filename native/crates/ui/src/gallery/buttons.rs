//! Gallery section: buttons, pills and floating surfaces (F-020).
//!
//! Every button variant in every state, the leading glyph at each size, a
//! busy action to start and stop, the icon button variants at every size and
//! in every state, the pills and the value pill, then the floating surfaces:
//! the jump button, which arrives and leaves on demand, an action bar with a
//! toggle, and the composer plate, which can be marked as a drop target.
//! Fixed pointer states are previews; the live controls answer the pointer
//! and the keyboard. Every control is an automation node
//! `gallery.buttons.<part>`.

use crate::automation::{Automation as _, Node, Role};
use crate::button::{Button, ButtonVariant};
use crate::floating::{ActionBar, ComposerPlate, JumpToLatest};
use crate::icon::{Glyph, IconButton, IconButtonVariant, IconName, Symbol};
use crate::interaction::Interaction;
use crate::pill::{Pill, ValuePill};
use crate::theme::ActiveTheme as _;
use crate::tokens::{ControlSize, space, text};
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight, IntoElement,
    ParentElement as _, Pixels, Render, SharedString, Styled as _, Window, div, px,
};

/// The width of the labels' column. A gallery measure, not a token.
const LABEL: Pixels = px(140.);
/// A narrow box that makes a pill cut its label short. A gallery measure.
const NARROW: Pixels = px(96.);
/// The composer plate's width in the gallery. A gallery measure.
const PLATE: Pixels = px(480.);

const SIZES: [(ControlSize, &str); 4] = [
    (ControlSize::Small, "24"),
    (ControlSize::Medium, "28"),
    (ControlSize::Large, "32"),
    (ControlSize::XLarge, "38"),
];

pub struct ButtonsSection {
    busy: bool,
    jump: bool,
    reply: bool,
    dropping: bool,
    model_open: bool,
}

impl ButtonsSection {
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            busy: false,
            jump: true,
            reply: false,
            dropping: false,
            model_open: false,
        })
    }
}

fn heading(title: &'static str, cx: &App) -> Div {
    div()
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().colors.text_tertiary)
        .child(title)
}

fn row(label: impl Into<SharedString>, cx: &App) -> Div {
    div().flex().items_center().gap(space::LG).child(
        div()
            .w(LABEL)
            .flex_none()
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .text_color(cx.theme().colors.text_secondary)
            .child(label.into()),
    )
}

fn group(title: &'static str, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(space::MD)
        .child(heading(title, cx))
}

fn variant_name(variant: ButtonVariant) -> &'static str {
    match variant {
        ButtonVariant::Primary => "Primary",
        ButtonVariant::Secondary => "Secondary",
        ButtonVariant::Ghost => "Ghost",
        ButtonVariant::Destructive => "Destructive",
    }
}

fn icon_variant_name(variant: IconButtonVariant) -> &'static str {
    match variant {
        IconButtonVariant::Ghost => "Ghost",
        IconButtonVariant::Round => "Round",
        IconButtonVariant::Floating => "Floating",
        IconButtonVariant::Solid => "Solid",
    }
}

/// The fixed states every button variant is shown in.
const STATES: [&str; 6] = ["rest", "hover", "pressed", "focus", "on", "disabled"];

fn button_in(variant: ButtonVariant, state: &'static str) -> Button {
    let name = variant_name(variant);
    let button = Button::new(
        format!("gallery.buttons.button.{}.{state}", name.to_lowercase()),
        name,
    )
    .variant(variant);
    match state {
        "hover" => button.preview(Interaction::HOVERED),
        "pressed" => button.preview(Interaction::PRESSED),
        "focus" => button.preview_focus(),
        "on" => button.checked(true),
        "disabled" => button.disabled(true),
        _ => button,
    }
}

impl ButtonsSection {
    fn buttons(&self, cx: &App) -> Div {
        group("Buttons: rest, hover, pressed, focus, on, disabled", cx).children(
            ButtonVariant::ALL.map(|variant| {
                row(variant_name(variant), cx)
                    .children(STATES.map(|state| button_in(variant, state)))
            }),
        )
    }

    fn glyphs_and_busy(&self, cx: &mut Context<Self>) -> Div {
        let toggle = cx.listener(|section, _: &ClickEvent, _, cx| {
            section.busy = !section.busy;
            cx.notify();
        });
        group("Leading glyph at each size, and busy", cx)
            .child(
                row("Sizes 24 to 38", cx).children(SIZES.map(|(size, name)| {
                    Button::new(format!("gallery.buttons.size.{name}"), "Add account")
                        .icon(IconName::Plus)
                        .size(size)
                })),
            )
            .child(
                row("Busy after 200 ms", cx)
                    .child(
                        Button::new("gallery.buttons.busy.toggle", "Start")
                            .variant(ButtonVariant::Primary)
                            .checked(self.busy)
                            .on_click(toggle),
                    )
                    .child(
                        Button::new("gallery.buttons.busy.refresh", "Refresh")
                            .icon(IconName::RefreshCw)
                            .busy(self.busy),
                    )
                    .child(
                        Button::new("gallery.buttons.busy.save", "Save")
                            .variant(ButtonVariant::Primary)
                            .busy(self.busy),
                    )
                    .child(
                        Button::new("gallery.buttons.busy.delete", "Delete")
                            .variant(ButtonVariant::Destructive)
                            .icon(IconName::Trash)
                            .busy(self.busy),
                    )
                    .child(
                        IconButton::new("gallery.buttons.busy.icon", IconName::RefreshCw, "Reload")
                            .variant(IconButtonVariant::Round)
                            .busy(self.busy),
                    ),
            )
    }

    fn icon_buttons(&self, cx: &App) -> Div {
        let sample = |variant: IconButtonVariant, suffix: &str| {
            let name = icon_variant_name(variant).to_lowercase();
            let face = if variant == IconButtonVariant::Floating {
                Symbol::JumpToLatest
            } else {
                Symbol::Search
            };
            IconButton::new(
                format!("gallery.buttons.icon.{name}.{suffix}"),
                face,
                face.label(),
            )
            .variant(variant)
        };
        group(
            "Icon buttons: 24, 28, 32, 38, then hover, pressed, selected, disabled",
            cx,
        )
        .children(IconButtonVariant::ALL.map(|variant| {
            row(icon_variant_name(variant), cx)
                .children(SIZES.map(|(size, name)| sample(variant, name).size(size)))
                .child(sample(variant, "hover").preview(Interaction::HOVERED))
                .child(sample(variant, "pressed").preview(Interaction::PRESSED))
                .child(sample(variant, "selected").selected(true))
                .child(sample(variant, "disabled").disabled(true))
        }))
    }

    fn pills(&self, cx: &mut Context<Self>) -> Div {
        let open = cx.listener(|section, _: &ClickEvent, _, cx| {
            section.model_open = !section.model_open;
            cx.notify();
        });
        group("Pills", cx)
            .child(
                row("Kinds", cx)
                    .child(Pill::new("gallery.buttons.pill.plain", "Files"))
                    .child(
                        Pill::new("gallery.buttons.pill.glyph", "Attach").icon(IconName::Paperclip),
                    )
                    .child(
                        Pill::new("gallery.buttons.pill.menu", "Model")
                            .icon(IconName::Sparkles)
                            .chevron()
                            .expanded(self.model_open)
                            .on_click(open),
                    )
                    .child(Pill::new("gallery.buttons.pill.count", "Changes").count(12))
                    .child(
                        ValuePill::new("gallery.buttons.pill.value", "Elapsed", "1m 20s")
                            .icon(IconName::Clock),
                    ),
            )
            .child(
                row("States", cx)
                    .child(
                        Pill::new("gallery.buttons.pill.hover", "Hover")
                            .preview(Interaction::HOVERED),
                    )
                    .child(
                        Pill::new("gallery.buttons.pill.pressed", "Pressed")
                            .preview(Interaction::PRESSED),
                    )
                    .child(Pill::new("gallery.buttons.pill.focus", "Focus").preview_focus())
                    .child(Pill::new("gallery.buttons.pill.selected", "Selected").selected(true))
                    .child(Pill::new("gallery.buttons.pill.disabled", "Disabled").disabled(true))
                    .child(
                        div().w(NARROW).flex().child(
                            Pill::new("gallery.buttons.pill.narrow", "A long model name")
                                .chevron()
                                .tooltip("A long model name"),
                        ),
                    ),
            )
    }

    fn floating(&self, cx: &mut Context<Self>) -> Div {
        let colors = cx.theme().colors;
        let jump = cx.listener(|section, _: &ClickEvent, _, cx| {
            section.jump = !section.jump;
            cx.notify();
        });
        let reply = cx.listener(|section, _: &ClickEvent, _, cx| {
            section.reply = !section.reply;
            cx.notify();
        });
        let drop = cx.listener(|section, _: &ClickEvent, _, cx| {
            section.dropping = !section.dropping;
            cx.notify();
        });
        let dock = |id: &str, name: IconName, label: &'static str| {
            IconButton::new(format!("gallery.buttons.bar.{id}"), name, label)
                .variant(IconButtonVariant::Round)
                .size(ControlSize::XLarge)
        };
        let reply = IconButton::new("gallery.buttons.bar.reply", IconName::Reply, "Reply")
            .variant(IconButtonVariant::Round)
            .size(ControlSize::XLarge)
            .selected(self.reply)
            .on_click(reply);
        group("Floating surfaces", cx)
            .child(
                row("Jump to latest", cx)
                    .child(
                        Button::new(
                            "gallery.buttons.jump.toggle",
                            if self.jump { "Hide" } else { "Show" },
                        )
                        .checked(self.jump)
                        .on_click(jump),
                    )
                    .child(
                        div()
                            .h(ControlSize::XLarge.height())
                            .flex()
                            .items_center()
                            .child(JumpToLatest::new("gallery.buttons.jump", self.jump)),
                    ),
            )
            .child(
                row("Action bar", cx).child(
                    ActionBar::new("gallery.buttons.bar", "Actions")
                        .child(reply)
                        .child(dock("copy", IconName::Copy, "Copy"))
                        .child(dock("download", IconName::Download, "Download file"))
                        .divider()
                        .child(dock("open", IconName::ExternalLink, "Open in new window")),
                ),
            )
            .child(
                row("Composer plate", cx)
                    .child(
                        Button::new("gallery.buttons.plate.drop", "Drag over")
                            .checked(self.dropping)
                            .on_click(drop),
                    )
                    .child(
                        ComposerPlate::new("gallery.buttons.plate", "Composer")
                            .drop_target(self.dropping)
                            .w(PLATE)
                            .p(space::MD)
                            .gap(space::SM)
                            .child(
                                div()
                                    .px(space::MD)
                                    .text_size(text::READING.0)
                                    .line_height(text::READING.1)
                                    .text_color(colors.text_tertiary)
                                    .child("Ask anything"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(space::MD)
                                    .child(
                                        IconButton::new(
                                            "gallery.buttons.plate.attach",
                                            IconName::Paperclip,
                                            "Attach files",
                                        )
                                        .variant(IconButtonVariant::Round)
                                        .glyph(Glyph::COMPOSER),
                                    )
                                    .child(
                                        Pill::new("gallery.buttons.plate.model", "Model").chevron(),
                                    )
                                    .child(div().flex_1())
                                    .child(
                                        IconButton::new(
                                            "gallery.buttons.plate.send",
                                            Symbol::Send,
                                            "Send",
                                        )
                                        .variant(IconButtonVariant::Solid),
                                    ),
                            ),
                    ),
            )
    }
}

impl Render for ButtonsSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(space::XXL)
            .child(self.buttons(cx))
            .child(self.glyphs_and_busy(cx))
            .child(self.icon_buttons(cx))
            .child(self.pills(cx))
            .child(self.floating(cx))
            .automation(Node::new(
                "gallery.buttons",
                Role::Region,
                "Buttons, pills and floating surfaces",
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Scheme;
    use crate::testkit::{self, Harness, Options};
    use std::time::Duration;

    #[gpui_kit::test]
    fn the_section_shows_every_control_in_both_schemes(cx: &mut gpui_kit::TestAppContext) {
        for scheme in [Scheme::Dark, Scheme::Light] {
            testkit::init(cx, scheme);
            let options = Options::new(1100., 1100.).scheme(scheme);
            let mut ui = Harness::mount(cx, options, |_, cx| ButtonsSection::new(cx));
            let tree = ui.frame();
            tree.assert_no_conflicts();
            assert_eq!(tree.unlabeled().count(), 0);
            for variant in ["primary", "secondary", "ghost", "destructive"] {
                for state in STATES {
                    assert!(tree.contains(&format!("gallery.buttons.button.{variant}.{state}")));
                }
            }
            assert!(
                tree.expect("gallery.buttons.button.ghost.on")
                    .states
                    .checked
            );
            assert!(
                tree.expect("gallery.buttons.icon.round.selected")
                    .states
                    .selected
            );
            assert_eq!(
                tree.expect("gallery.buttons.pill.count").value.as_deref(),
                Some("12")
            );
            assert_eq!(
                tree.expect("gallery.buttons.pill.value").value.as_deref(),
                Some("1m 20s")
            );
            assert!(tree.contains("gallery.buttons.jump"));
            assert!(tree.contains("gallery.buttons.bar"));
            assert!(tree.contains("gallery.buttons.plate"));

            // The busy demo: everything busy at once, loaders after 200 ms.
            ui.click("gallery.buttons.busy.toggle");
            ui.advance(Duration::from_millis(200));
            let tree = ui.frame();
            for id in ["refresh", "save", "delete", "icon"] {
                let node = tree.expect(&format!("gallery.buttons.busy.{id}"));
                assert!(node.states.busy, "{id}");
                assert!(
                    tree.contains(&format!("gallery.buttons.busy.{id}.loader")),
                    "{id}"
                );
            }
            // The jump button leaves on demand.
            ui.click("gallery.buttons.jump.toggle");
            ui.advance(Duration::from_millis(200));
            assert!(!ui.frame().contains("gallery.buttons.jump"));
        }
    }
}
