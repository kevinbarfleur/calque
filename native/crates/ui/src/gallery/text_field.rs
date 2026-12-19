//! Gallery section: text fields.
//!
//! Every state side by side, in both box sizes, then a small form that
//! behaves as every form of the application must: Enter saves, Escape or
//! Cancel puts back the last saved value, an empty name is refused with a
//! shake and a reason that leaves on the next edit, and the values stay while
//! the section lives. Reduced motion is switched in the motion section; the
//! refusal then flashes the edge instead. Every field is an automation node
//! `gallery.text_field.<name>`; the form's outcome is
//! `gallery.text_field.form.status`.

use crate::automation::{Automation as _, Node, Role};
use crate::interaction::Interaction;
use crate::refusal::Refusal;
use crate::text_field::{FieldSize, TextField};
use crate::theme::ActiveTheme as _;
use crate::tokens::{space, text};
use crate::{Button, ButtonVariant};
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight, IntoElement,
    ParentElement as _, Pixels, Render, SharedString, Styled as _, Window, div, px,
};

/// The width of a caption, and of a field. Gallery measures, not tokens.
const CAPTION: Pixels = px(128.);
const FIELD: Pixels = px(280.);

/// The reason an empty name is refused.
const NAME_REQUIRED: &str = "Enter a name.";

/// The name the form starts with: a sample project, never the product's
/// own name, which `branding/app.json` owns.
const SAMPLE_NAME: &str = "Garden planner";

/// The text states of the section, one per field drawn.
struct States {
    rest: Entity<InputState>,
    hovered: Entity<InputState>,
    focused: Entity<InputState>,
    filled: Entity<InputState>,
    disabled: Entity<InputState>,
    read_only: Entity<InputState>,
    invalid: Entity<InputState>,
    busy: Entity<InputState>,
    secret: Entity<InputState>,
    search: Entity<InputState>,
    compact: Entity<InputState>,
    notes: Entity<TextareaState>,
}

pub struct TextFieldSection {
    states: States,
    name: Entity<InputState>,
    /// The value the form last saved, which Cancel puts back.
    saved: SharedString,
    error: Option<SharedString>,
    refusal: Refusal,
    status: SharedString,
}

impl TextFieldSection {
    pub fn new(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let mut line = |value: &str, masked: bool| {
                let value = value.to_string();
                cx.new(|cx| {
                    InputState::new(window, cx)
                        .masked(masked)
                        .default_value(value)
                })
            };
            let name = line(SAMPLE_NAME, false);
            let (rest, hovered) = (line("", false), line("", false));
            let focused = line("Focused from the keyboard", false);
            let filled = line("Release notes", false);
            let disabled = line("Unavailable", false);
            let read_only = line("main", false);
            let invalid = line("", false);
            let busy = line("design", false);
            let secret = line("not shown", true);
            let search = line("", false);
            let compact = line("http://localhost:4096", false);
            let notes = cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 6));
            let states = States {
                rest,
                hovered,
                focused,
                filled,
                disabled,
                read_only,
                invalid,
                busy,
                secret,
                search,
                compact,
                notes,
            };
            // A refusal's reason leaves on the next edit (PLT-20).
            cx.subscribe(&name, |section: &mut Self, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) && section.error.take().is_some() {
                    cx.notify();
                }
            })
            .detach();
            Self {
                states,
                name,
                saved: SAMPLE_NAME.into(),
                error: None,
                refusal: Refusal::default(),
                status: "Nothing saved yet".into(),
            }
        })
    }

    /// Saves the name, or refuses an empty one.
    fn save(&mut self, value: SharedString, cx: &mut Context<Self>) {
        if value.trim().is_empty() {
            self.error = Some(NAME_REQUIRED.into());
            self.refusal.raise();
            self.status = "Refused".into();
        } else {
            self.error = None;
            self.status = format!("Saved {value}").into();
            self.saved = value;
        }
        cx.notify();
    }

    /// Puts the last saved name back.
    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let saved = self.saved.clone();
        self.name
            .update(cx, |state, cx| state.set_value(saved, window, cx));
        self.error = None;
        self.status = "Cancelled".into();
        cx.notify();
    }
}

fn caption(label: &'static str, cx: &App) -> Div {
    div()
        .w(CAPTION)
        .flex_none()
        .text_size(text::SMALL.0)
        .line_height(text::SMALL.1)
        .text_color(cx.theme().colors.text_tertiary)
        .child(label)
}

fn row(label: &'static str, field: impl IntoElement, cx: &App) -> Div {
    div()
        .flex()
        .items_start()
        .gap(space::LG)
        .child(caption(label, cx))
        .child(div().w(FIELD).child(field))
}

fn heading(title: &'static str, cx: &App) -> Div {
    div()
        .text_size(text::BODY.0)
        .line_height(text::BODY.1)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().colors.text_secondary)
        .child(title)
}

impl TextFieldSection {
    fn states(&self, cx: &App) -> Div {
        let states = &self.states;
        let id = |name: &str| format!("gallery.text_field.{name}");
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(heading("States", cx))
            .child(row(
                "Rest",
                TextField::new(id("rest"), "Title", &states.rest).placeholder("Untitled"),
                cx,
            ))
            .child(row(
                "Hover",
                TextField::new(id("hovered"), "Title", &states.hovered)
                    .placeholder("Untitled")
                    .preview(Interaction::HOVERED),
                cx,
            ))
            .child(row(
                "Focus",
                TextField::new(id("focused"), "Title", &states.focused).preview_focus(),
                cx,
            ))
            .child(row(
                "Filled",
                TextField::new(id("filled"), "Title", &states.filled).clearable(),
                cx,
            ))
            .child(row(
                "Disabled",
                TextField::new(id("disabled"), "Title", &states.disabled).disabled(true),
                cx,
            ))
            .child(row(
                "Read-only",
                TextField::new(id("read_only"), "Branch", &states.read_only).read_only(true),
                cx,
            ))
            .child(row(
                "Invalid",
                TextField::new(id("invalid"), "Title", &states.invalid)
                    .placeholder("Untitled")
                    .error(Some("A title is required.")),
                cx,
            ))
            .child(row(
                "Busy",
                TextField::search(id("busy"), "Search chats", &states.busy).busy(true),
                cx,
            ))
            .child(row(
                "Masked",
                TextField::new(id("secret"), "Token", &states.secret),
                cx,
            ))
    }

    fn kinds(&self, cx: &App) -> Div {
        let states = &self.states;
        let id = |name: &str| format!("gallery.text_field.{name}");
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(heading("Kinds", cx))
            .child(row(
                "Search",
                TextField::search(id("search"), "Search chats", &states.search),
                cx,
            ))
            .child(row(
                "Compact, labelled",
                TextField::new(id("compact"), "Server address", &states.compact)
                    .size(FieldSize::Compact)
                    .labelled()
                    .clearable(),
                cx,
            ))
            .child(row(
                "Several lines",
                TextField::multiline(id("notes"), "Notes", &states.notes)
                    .placeholder("Shift+Enter or Enter for a new line, Ctrl+Enter to submit"),
                cx,
            ))
    }

    fn form(&self, cx: &mut Context<Self>) -> Div {
        let colors = cx.theme().colors;
        let name = self.name.clone();
        let cancel = cx.listener(|section, _: &(), window, cx| section.cancel(window, cx));
        div()
            .flex()
            .flex_col()
            .gap(space::LG)
            .child(heading("Form", cx))
            .child(
                div().w(FIELD).child(
                    TextField::new("gallery.text_field.form.name", "Name", &self.name)
                        .labelled()
                        .clearable()
                        .error(self.error.clone())
                        .refusal(self.refusal)
                        .on_submit(cx.listener(|section, value: &SharedString, _, cx| {
                            section.save(value.clone(), cx)
                        }))
                        .on_cancel(move |window, cx| cancel(&(), window, cx)),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::MD)
                    .child(
                        Button::new("gallery.text_field.form.cancel", "Cancel").on_click(
                            cx.listener(|section, _: &ClickEvent, window, cx| {
                                section.cancel(window, cx)
                            }),
                        ),
                    )
                    .child(
                        Button::new("gallery.text_field.form.save", "Save")
                            .variant(ButtonVariant::Primary)
                            .on_click(cx.listener(move |section, _: &ClickEvent, _, cx| {
                                let value = name.read(cx).value();
                                section.save(value, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(colors.text_secondary)
                    .child(self.status.clone())
                    .automation(Node::new(
                        "gallery.text_field.form.status",
                        Role::Status,
                        self.status.clone(),
                    )),
            )
    }
}

impl Render for TextFieldSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(space::XXL)
            .child(self.states(cx))
            .child(self.kinds(cx))
            .child(self.form(cx))
            .automation(Node::new("gallery.text_field", Role::Region, "Text fields"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{Harness, Options};
    use gpui_kit::TestAppContext;

    fn section(cx: &TestAppContext) -> Harness<TextFieldSection> {
        Harness::mount(cx, Options::new(900., 1100.), TextFieldSection::new)
    }

    fn status(ui: &mut Harness<TextFieldSection>) -> String {
        ui.find("gallery.text_field.form.status").label.to_string()
    }

    #[gpui_kit::test]
    fn the_section_shows_every_state_once(cx: &mut TestAppContext) {
        let mut ui = section(cx);
        let tree = ui.frame();
        tree.assert_no_conflicts();
        assert_eq!(tree.unlabeled().count(), 0);
        for name in [
            "rest",
            "hovered",
            "focused",
            "filled",
            "disabled",
            "read_only",
            "invalid",
            "busy",
            "secret",
            "search",
            "compact",
            "notes",
            "form.name",
        ] {
            let node = tree.expect(&format!("gallery.text_field.{name}"));
            assert_eq!(node.role, Role::TextField, "{name}");
        }
        assert!(tree.expect("gallery.text_field.hovered").states.hovered);
        assert!(
            tree.expect("gallery.text_field.focused")
                .states
                .focus_visible
        );
        assert!(tree.expect("gallery.text_field.disabled").states.disabled);
        assert!(tree.expect("gallery.text_field.read_only").states.read_only);
        assert!(tree.expect("gallery.text_field.invalid").states.invalid);
        assert!(tree.expect("gallery.text_field.busy").states.busy);
        assert_eq!(
            tree.expect("gallery.text_field.invalid")
                .description
                .as_deref(),
            Some("A title is required.")
        );
        assert_eq!(
            tree.expect("gallery.text_field.secret").value.as_deref(),
            Some("\u{2022}".repeat(9).as_str())
        );
        assert!(tree.contains("gallery.text_field.filled.clear"));
        assert_eq!(
            tree.expect("gallery.text_field.form.name").value.as_deref(),
            Some(SAMPLE_NAME)
        );
    }

    /// The form's sample name is never the product's (task-303).
    #[test]
    fn the_sample_name_is_not_the_product() {
        let app: serde_json::Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../branding/app.json"
        )))
        .unwrap();
        let product = app["displayName"].as_str().unwrap();
        assert!(!SAMPLE_NAME.contains(product), "{SAMPLE_NAME}");
    }

    #[gpui_kit::test]
    fn the_form_saves_on_enter_refuses_an_empty_name_and_cancels(cx: &mut TestAppContext) {
        let mut ui = section(cx);
        let field = "gallery.text_field.form.name";
        ui.click(field);
        ui.press("ctrl-a backspace");
        ui.press("enter");
        assert_eq!(status(&mut ui), "Refused");
        let refused = ui.find(field);
        assert_eq!(
            refused.description.as_deref(),
            Some(NAME_REQUIRED),
            "the reason shows under the field"
        );
        assert!(refused.states.invalid);
        // The reason leaves on the next edit.
        ui.type_text("Atelier");
        let edited = ui.find(field);
        assert_eq!(edited.description, None);
        assert!(!edited.states.invalid);
        ui.press("enter");
        assert_eq!(status(&mut ui), "Saved Atelier");
        // Escape puts back the last saved value, and keeps it.
        ui.type_text(" draft");
        assert_eq!(ui.find(field).value.as_deref(), Some("Atelier draft"));
        ui.press("escape");
        assert_eq!(status(&mut ui), "Cancelled");
        assert_eq!(ui.find(field).value.as_deref(), Some("Atelier"));
        // The buttons do the same.
        ui.click(field);
        ui.type_text("s");
        ui.click("gallery.text_field.form.save");
        assert_eq!(status(&mut ui), "Saved Ateliers");
        ui.click(field);
        ui.type_text("!");
        ui.click("gallery.text_field.form.cancel");
        assert_eq!(ui.find(field).value.as_deref(), Some("Ateliers"));
    }
}
