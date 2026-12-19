//! The Inspector's Details tab (`docs/screens.md`, "Right panel"): the
//! entity selected in the Outliner, read only.
//!
//! # Anatomy
//!
//! - Its name and its `#id`, then chips: its kind, the core's French word,
//!   and "Repoussoir" when the scene sets it as a foreground framer.
//! - Its parameters, read from the service (`/api/scenes/<scene>/entity/<id>`,
//!   once per revision of the scene), as labelled fields in English
//!   ([`Param::of`]): a position or a lean as two boxes `x` and `z`, a
//!   measure as one box, a colour as its swatch and its three numbers, a
//!   path as its count of points. A key this build does not name keeps its
//!   French key. A measure's box and each axis's are fields: Enter sets
//!   the number (`entity.set`, with the parameter's other numbers as they
//!   are) as a named change, which the core checks and the scene renders;
//!   a text that is not a number, or a write the rule refuses, says why
//!   under the box. Colours and other values are read only.
//! - Its last change: the change's id and label, then its author, moment
//!   and revision.
//! - Frame in board, Isolate and Revert, drawn disabled with the reason
//!   their rule gives (`entity.frame`, `entity.isolate`, `entity.revert`).
//!
//! The service serves the parameters of some entities only; for the
//! others it answers that it does not know them, and the tab says so in a
//! quiet line under the chips.

use super::Shell;
use super::content;
use super::panel::entity_last_change;
use crate::commands::{Command, Invocation, Refusal, Runs as _};
use crate::library::{Content, Load};
use crate::metrics::FIELD_LABEL;
use crate::navigation::{self, Item, slug};
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::Value;
use service::model::{Entity as SceneEntity, EntityDetail};
use ui::automation::{Node, Role};
use ui::tokens::{ControlSize, radius, space, stroke, text};
use ui::{ActiveTheme as _, Automation as _, Button, ButtonVariant, FieldSize, TextField};

const SCOPE: &str = "panel.details";
/// What the core is asked to write while a number field's change runs:
/// `set:<entity>.<key>` (`Content::writing`).
pub(crate) const SET_WRITE: &str = "set:";

/// What the tab's fields need to write: the study, the entity, why the
/// application cannot write now, and what it writes, if anything.
struct Editing<'a> {
    study: &'a str,
    entity: &'a str,
    refusal: Option<&'static str>,
    writing: Option<&'a str>,
}

/// One number of a parameter, with the parameter's others.
#[derive(Clone, Copy)]
struct Slot<'a> {
    key: &'a str,
    numbers: &'a [f64],
    index: usize,
    axis: Option<&'static str>,
}

/// The value a number field gives `entity.set`: the parameter's numbers
/// with `typed` in place of the one at `index`, a measure as its one
/// number; whole numbers without decimals.
pub fn typed_value(numbers: &[f64], index: usize, typed: f64, alone: bool) -> Value {
    let number = |value: f64| {
        let whole = value.round();
        if (value - whole).abs() < 1e-9 && whole.abs() < 1e15 {
            Value::from(whole as i64)
        } else {
            Value::from(value)
        }
    };
    if alone {
        return number(typed);
    }
    let mut numbers = numbers.to_vec();
    if let Some(slot) = numbers.get_mut(index) {
        *slot = typed;
    }
    Value::Array(numbers.into_iter().map(number).collect())
}

/// How a parameter reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A position or a direction on the ground: `x` and `z`, or `x`, `y`
    /// and `z`.
    Axes,
    /// One number.
    Measure,
    /// A colour, three numbers from 0 to 1.
    Colour,
    /// A path's points, counted.
    Points,
    /// Anything else, as its text.
    Text,
}

/// A parameter's English label and shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Param {
    pub label: &'static str,
    pub shape: Shape,
}

impl Param {
    /// The parameters this build names, in the order the tab lists them.
    pub const KNOWN: [(&'static str, Param); 14] = [
        ("at", Param::new("Position", Shape::Axes)),
        ("penche", Param::new("Lean", Shape::Axes)),
        ("cap", Param::new("Heading", Shape::Measure)),
        ("h", Param::new("Height", Shape::Measure)),
        ("largeur", Param::new("Width", Shape::Measure)),
        ("profondeur", Param::new("Depth", Shape::Measure)),
        ("toit", Param::new("Roof", Shape::Measure)),
        ("rayon", Param::new("Radius", Shape::Measure)),
        ("couronne", Param::new("Crown", Shape::Measure)),
        ("points", Param::new("Points", Shape::Points)),
        ("feuillage", Param::new("Foliage", Shape::Colour)),
        ("couleur", Param::new("Colour", Shape::Colour)),
        ("mur", Param::new("Wall", Shape::Colour)),
        ("couverture", Param::new("Roof cover", Shape::Colour)),
    ];

    const fn new(label: &'static str, shape: Shape) -> Self {
        Self { label, shape }
    }

    /// The label and shape of a key: its English name when this build
    /// knows it, its French key otherwise.
    pub fn of(key: &str) -> Option<Self> {
        Self::KNOWN
            .iter()
            .find(|(known, _)| *known == key)
            .map(|(_, param)| *param)
    }
}

/// A parameter's name as the application says it: its English label when
/// this build knows it, its key otherwise.
pub(crate) fn param_label(key: &str) -> String {
    Param::of(key).map_or_else(|| key.to_string(), |param| param.label.to_string())
}

/// The keys shown as chips rather than fields.
const CHIPS: [&str; 1] = ["repoussoir"];

/// The parameters of an entity in the tab's order: the known ones in
/// [`Param::KNOWN`]'s order, then the others by key.
pub fn ordered(detail: &EntityDetail) -> Vec<(&str, &Value)> {
    let mut known: Vec<(&str, &Value)> = Param::KNOWN
        .iter()
        .filter_map(|(key, _)| detail.params.get(*key).map(|value| (*key, value)))
        .collect();
    let mut others: Vec<(&str, &Value)> = detail
        .params
        .iter()
        .filter(|(key, _)| Param::of(key).is_none() && !CHIPS.contains(&key.as_str()))
        .map(|(key, value)| (key.as_str(), value))
        .collect();
    others.sort_by(|a, b| a.0.cmp(b.0));
    known.extend(others);
    known
}

/// A number as the tab writes it: one decimal when that is exact, else up
/// to three, "6.0", "0.16".
pub fn number_text(value: f64) -> String {
    if (value * 10.).fract().abs() < 1e-9 {
        format!("{value:.1}")
    } else {
        let text = format!("{value:.3}");
        text.trim_end_matches('0').to_string()
    }
}

/// A value of another shape, as a line.
pub fn value_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(true) => "Yes".into(),
        Value::Bool(false) => "No".into(),
        Value::Number(number) => number
            .as_f64()
            .map_or_else(|| number.to_string(), number_text),
        Value::Null => "Nothing".into(),
        other => other.to_string(),
    }
}

/// The names of the axes of `count` numbers.
fn axes(count: usize) -> &'static [&'static str] {
    match count {
        2 => &["x", "z"],
        3 => &["x", "y", "z"],
        _ => &[],
    }
}

impl Shell {
    /// Asks for the parameters of the entity selected in `study`.
    pub(super) fn want_entity(&mut self, study: &str, cx: &mut Context<Self>) {
        let Some(id) = self.panel.selected_in(study).map(str::to_string) else {
            return;
        };
        if let Some(library) = crate::library::global(cx) {
            library.update(cx, |library, cx| library.want_entity(study, &id, cx));
        }
    }

    /// Details: the selected entity.
    pub(super) fn details(
        &self,
        item: &Item,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(name) = item.study() else {
            return vec![self.panel_line(format!("{SCOPE}.empty"), super::panel::NOT_SERVED, cx)];
        };
        let Some(scene) = super::tree::scene(item, content) else {
            return vec![self.panel_line(
                format!("{SCOPE}.empty"),
                "Select an entity in the Outliner of a data scene to see its fields.",
                cx,
            )];
        };
        let selected = self.panel.selected_in(name);
        let Some(entity) =
            selected.and_then(|id| scene.entities.iter().find(|entity| entity.id == id))
        else {
            return vec![self.panel_line(
                format!("{SCOPE}.empty"),
                "Select an entity in the Outliner to see its fields.",
                cx,
            )];
        };
        let detail = content.entity(name, &entity.id).cloned();
        let mut parts = vec![self.entity_heading(entity, detail.as_ref(), cx)];
        match detail {
            Some(Load::Ready(detail)) => {
                let writing = content
                    .writing
                    .as_ref()
                    .filter(|(scene, _)| scene == name)
                    .map(|(_, change)| change.as_str());
                let editing = Editing {
                    study: name,
                    entity: &entity.id,
                    refusal: content.write_refusal(),
                    writing,
                };
                for (key, value) in ordered(&detail) {
                    parts.push(self.param_field(&detail, key, value, &editing, window, cx));
                }
            }
            Some(Load::Failed(reason)) => parts.push(self.quiet_line(
                format!("{SCOPE}.params"),
                "Its parameters are not served.",
                Some(reason),
                cx,
            )),
            Some(Load::Loading) | None => parts.push(self.quiet_line(
                format!("{SCOPE}.params"),
                "Reading its parameters.",
                None,
                cx,
            )),
        }
        parts.push(self.last_change(item, entity, content, cx));
        parts
    }

    /// The entity's name, its id and its chips.
    fn entity_heading(
        &self,
        entity: &SceneEntity,
        detail: Option<&Load<std::sync::Arc<EntityDetail>>>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let framer = detail
            .and_then(Load::ready)
            .and_then(|detail| detail.params.get("repoussoir"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let chip = |id: String, said: String| {
            div()
                .flex_none()
                .px(space::SM)
                .rounded(radius::CONTROL)
                .bg(colors.wash(colors.state.plate))
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(colors.text_secondary)
                .child(said.clone())
                .automation(Node::new(id, Role::Text, said))
        };
        div()
            .flex()
            .flex_col()
            .gap(space::SM)
            .pb(space::SM)
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(space::SM)
                    .min_w_0()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(text::TITLE.0)
                            .line_height(text::TITLE.1)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text)
                            .child(entity.name.clone())
                            .automation(Node::new(
                                format!("{SCOPE}.name"),
                                Role::Heading,
                                entity.name.clone(),
                            )),
                    )
                    .child(
                        div()
                            .flex_none()
                            .font_family(ui::fonts::MONO)
                            .text_size(text::SMALL.0)
                            .text_color(colors.text_tertiary)
                            .child(format!("#{}", entity.id))
                            .automation(
                                Node::new(format!("{SCOPE}.id"), Role::Text, "Id")
                                    .value(format!("#{}", entity.id)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(space::XS)
                    .child(chip(format!("{SCOPE}.kind"), entity.kind.clone()))
                    .when(entity.hidden, |chips| {
                        chips.child(chip(format!("{SCOPE}.hidden"), "Hidden".into()))
                    })
                    .when(framer, |chips| {
                        chips.child(chip(format!("{SCOPE}.repoussoir"), "Repoussoir".into()))
                    }),
            )
            .into_any_element()
    }

    /// A line of the tab in the quiet ink, with what failed in its tooltip.
    fn quiet_line(
        &self,
        id: String,
        said: &'static str,
        reason: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        div()
            .id(SharedString::from(id.clone()))
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .text_color(colors.text_tertiary)
            .child(said)
            .when_some(reason.clone(), |line, reason| {
                line.tooltip(ui::tooltip(reason))
            })
            .automation(Node::new(id, Role::Status, said).description(reason.unwrap_or_default()))
            .into_any_element()
    }

    /// A number field's state, made with the first frame that draws it; a
    /// value the core serves anew replaces the text it holds.
    fn param_input(
        &self,
        slot: &str,
        served: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let known = self.panel.params.borrow().get(slot).cloned();
        let field = match known {
            Some((field, shown)) if shown == served => return field,
            Some((field, _)) => field,
            None => cx.new(|cx| InputState::new(window, cx)),
        };
        let text = served.to_string();
        field.update(cx, |field, cx| field.set_value(text, window, cx));
        self.panel.param_errors.borrow_mut().remove(slot);
        self.panel
            .params
            .borrow_mut()
            .insert(slot.to_string(), (field.clone(), served.to_string()));
        field
    }

    /// One number of a parameter as a field: Enter sets it.
    fn number_field(
        &self,
        editing: &Editing,
        slot: Slot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let key = slot.key.to_string();
        let place = format!("{}/{}/{key}/{}", editing.study, editing.entity, slot.index);
        let served = number_text(slot.numbers[slot.index]);
        let field = self.param_input(&place, &served, window, cx);
        let error = self.panel.param_errors.borrow().get(&place).cloned();
        let id = match slot.axis {
            Some(axis) => format!("{SCOPE}.param.{}.{axis}", slug(&key)),
            None => format!("{SCOPE}.param.{}.value", slug(&key)),
        };
        let label = match slot.axis {
            Some(axis) => format!("{} {axis}", param_label(&key)),
            None => param_label(&key),
        };
        let busy = editing.writing == Some(format!("{SET_WRITE}{}.{key}", editing.entity).as_str());
        let (numbers, index, alone) = (slot.numbers.to_vec(), slot.index, slot.axis.is_none());
        let view = cx.entity().downgrade();
        let submit = move |text: &SharedString, window: &mut Window, cx: &mut App| {
            let (key, place) = (key.clone(), place.clone());
            let numbers = numbers.clone();
            let text = text.trim().replace(',', ".");
            let _ = view.update(cx, |this, cx| {
                let error = match text.parse::<f64>() {
                    Ok(typed) if typed.is_finite() => {
                        let value = typed_value(&numbers, index, typed, alone);
                        let set = Invocation::new(Command::EntitySet)
                            .text("key", key)
                            .text("value", value.to_string());
                        this.run(set, window, cx)
                            .err()
                            .map(|refusal| refusal.to_string())
                    }
                    _ => Some(format!("A number, such as 6.5, not \u{201c}{text}\u{201d}")),
                };
                match error {
                    Some(error) => this.panel.param_errors.borrow_mut().insert(place, error),
                    None => this.panel.param_errors.borrow_mut().remove(&place),
                };
                cx.notify();
            });
        };
        // Boxes line up by their top: one may say why under it.
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_start()
            .gap(space::XS)
            .children(slot.axis.map(|axis| {
                div()
                    .flex_none()
                    .h(FieldSize::Compact.height())
                    .flex()
                    .items_center()
                    .text_color(colors.text_tertiary)
                    .child(axis)
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .key_context(crate::commands::TEXT_CONTEXT)
                    .child(
                        TextField::new(id, label, &field)
                            .size(FieldSize::Compact)
                            .read_only(editing.refusal.is_some() && !busy)
                            .busy(busy)
                            .error(error)
                            .command(Command::EntitySet.id())
                            .on_submit(submit),
                    ),
            )
            .into_any_element()
    }

    /// A parameter's field: its label, then its value in its shape.
    fn param_field(
        &self,
        detail: &EntityDetail,
        key: &str,
        value: &Value,
        editing: &Editing,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let param = Param::of(key);
        let label: SharedString = param
            .map_or_else(|| key.to_string(), |p| p.label.to_string())
            .into();
        let shape = param.map_or(Shape::Text, |param| param.shape);
        let numbers = detail.numbers(key);
        let (said, body): (String, AnyElement) = match (shape, numbers) {
            (Shape::Axes, Some(numbers)) if !axes(numbers.len()).is_empty() => {
                let names = axes(numbers.len());
                let said = names
                    .iter()
                    .zip(&numbers)
                    .map(|(axis, n)| format!("{axis} {}", number_text(*n)))
                    .collect::<Vec<_>>()
                    .join(", ");
                let boxes: Vec<AnyElement> = names
                    .iter()
                    .enumerate()
                    .map(|(index, axis)| {
                        let slot = Slot {
                            key,
                            numbers: &numbers,
                            index,
                            axis: Some(axis),
                        };
                        self.number_field(editing, slot, window, cx)
                    })
                    .collect();
                (
                    said,
                    div()
                        .flex()
                        .items_start()
                        .gap(space::XS)
                        .children(boxes)
                        .into_any_element(),
                )
            }
            (Shape::Measure, Some(numbers)) if numbers.len() == 1 => {
                let said = number_text(numbers[0]);
                (
                    said.clone(),
                    div()
                        .flex()
                        .gap(space::XS)
                        .child(self.number_field(
                            editing,
                            Slot {
                                key,
                                numbers: &numbers,
                                index: 0,
                                axis: None,
                            },
                            window,
                            cx,
                        ))
                        // The second half stays empty, so a measure lines up
                        // with the axes above it.
                        .child(div().flex_1())
                        .into_any_element(),
                )
            }
            (Shape::Colour, Some(numbers)) if numbers.len() == 3 => {
                let swatch: Hsla = Rgba {
                    r: numbers[0] as f32,
                    g: numbers[1] as f32,
                    b: numbers[2] as f32,
                    a: 1.,
                }
                .into();
                let said = numbers
                    .iter()
                    .map(|n| number_text(*n))
                    .collect::<Vec<_>>()
                    .join(" ");
                (
                    said.clone(),
                    div()
                        .flex()
                        .items_center()
                        .gap(space::MD)
                        .child(
                            div()
                                .flex_none()
                                .size(FieldSize::Compact.height())
                                .rounded(FieldSize::Compact.radius())
                                .border(stroke::HAIRLINE)
                                .border_color(colors.hairline())
                                .bg(swatch),
                        )
                        .child(
                            div()
                                .font_family(ui::fonts::MONO)
                                .text_color(colors.text)
                                .child(said),
                        )
                        .into_any_element(),
                )
            }
            (Shape::Points, _) => {
                let count = value.as_array().map_or(0, Vec::len);
                let said = super::content::counted(count, "point", "points");
                (
                    said.clone(),
                    div().text_color(colors.text).child(said).into_any_element(),
                )
            }
            _ => {
                let said = value_text(value);
                (
                    said.clone(),
                    div()
                        .min_w_0()
                        .text_color(colors.text)
                        .child(said)
                        .into_any_element(),
                )
            }
        };
        // The label stays on the first line when a field says why it wrote
        // nothing under its box.
        div()
            .flex()
            .items_start()
            .gap(space::MD)
            .min_h(FieldSize::Compact.height())
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .child(
                div()
                    .flex_none()
                    .w(FIELD_LABEL)
                    .h(FieldSize::Compact.height())
                    .flex()
                    .items_center()
                    .text_color(colors.text_secondary)
                    .child(div().min_w_0().truncate().child(label.clone())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h(FieldSize::Compact.height())
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(body),
            )
            .automation(
                Node::new(format!("{SCOPE}.param.{}", slug(key)), Role::Text, label).value(said),
            )
            .into_any_element()
    }

    /// The entity's last change and the buttons that would act on it.
    fn last_change(
        &self,
        item: &Item,
        entity: &SceneEntity,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let history = super::tree::history(item, content);
        let history = history.as_deref().map(Vec::as_slice).unwrap_or_default();
        let mut lines: Vec<AnyElement> = Vec::new();
        // The last change whose operations touch the entity: its revision
        // may repeat after a revert.
        let change = entity
            .last
            .as_ref()
            .map(|last| (last, entity_last_change(history, &entity.id)));
        match &change {
            Some((last, change)) => {
                let title = match change {
                    Some(change) => format!("{}  {}", change.id, last.label),
                    None => last.label.clone(),
                };
                let mut facts = vec![last.actor.clone()];
                if let Some(moment) = content::moment(last.t.as_deref(), cx) {
                    facts.push(moment.to_string());
                }
                if let Some(rev) = &last.rev {
                    facts.push(super::board::short_rev(rev).to_string());
                }
                let facts = facts.join(" · ");
                lines.push(
                    div()
                        .text_color(colors.text)
                        .child(title.clone())
                        .automation(Node::new(format!("{SCOPE}.last"), Role::Text, title))
                        .into_any_element(),
                );
                lines.push(
                    div()
                        .text_color(colors.text_tertiary)
                        .child(facts.clone())
                        .automation(Node::new(format!("{SCOPE}.last.by"), Role::Text, facts))
                        .into_any_element(),
                );
            }
            None => lines.push(
                div()
                    .text_color(colors.text_tertiary)
                    .child("No named change has touched it.")
                    .automation(Node::new(
                        format!("{SCOPE}.last"),
                        Role::Text,
                        "No named change has touched it.",
                    ))
                    .into_any_element(),
            ),
        }
        let revert = match change.and_then(|(_, change)| change) {
            Some(change) => format!("Revert {}", change.id),
            None => "Revert".to_string(),
        };
        div()
            .mt(space::MD)
            .pt(space::MD)
            .border_t(stroke::HAIRLINE)
            .border_color(colors.hairline())
            .flex()
            .flex_col()
            .gap(space::XS)
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text_secondary)
                    .child("Last change"),
            )
            .children(lines)
            .child(
                div()
                    .pt(space::SM)
                    .flex()
                    .flex_wrap()
                    .gap(space::SM)
                    .child(self.refused_button(
                        "panel.details.frame",
                        "Frame in board",
                        Command::EntityFrame,
                        cx,
                    ))
                    .child(self.refused_button(
                        "panel.details.isolate",
                        "Isolate",
                        Command::EntityIsolate,
                        cx,
                    ))
                    .child(self.action_button(
                        "panel.details.revert",
                        revert,
                        Invocation::new(Command::EntityRevert),
                        cx,
                    )),
            )
            .into_any_element()
    }

    /// A button whose command is refused for now: drawn disabled, the reason
    /// in its tooltip.
    pub(super) fn refused_button(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        command: Command,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.action_button(id, label, Invocation::new(command), cx)
    }

    /// A small secondary button that runs `invocation`, its arguments
    /// included: disabled, with the reason in its tooltip, while the
    /// command's rule refuses it.
    pub(super) fn action_button(
        &self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        invocation: Invocation,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id: SharedString = id.into();
        let label: SharedString = label.into();
        let command = invocation.command;
        let reason = match invocation.check(&self.facts(cx)) {
            Err(Refusal::Disabled(reason)) => Some(reason.to_string()),
            Err(other) => Some(other.to_string()),
            Ok(()) => None,
        };
        let refused = reason.is_some();
        div()
            .id(SharedString::from(format!("{id}.tip")))
            .flex_none()
            .when_some(reason, |slot, reason| {
                slot.tooltip(ui::tooltip(format!("{label}\n{reason}")))
            })
            // The button is its own target inside a row.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                Button::new(id.clone(), label)
                    .variant(ButtonVariant::Secondary)
                    .size(ControlSize::Small)
                    .disabled(refused)
                    .runs(command, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let _ = this.run(invocation.clone(), window, cx);
                    })),
            )
            .into_any_element()
    }

    /// The selected entity's parameters as `state.get` reports them.
    pub(super) fn details_state(&self, cx: &App) -> serde_json::Value {
        let item = navigation::current(cx);
        let content = crate::library::content(cx);
        let Some(study) = item.study() else {
            return serde_json::Value::Null;
        };
        let Some(id) = self.panel.selected_in(study) else {
            return serde_json::Value::Null;
        };
        match content.entity(study, id) {
            Some(Load::Ready(detail)) => serde_json::json!({
                "state": "ready",
                "params": ordered(detail).iter().map(|(key, _)| *key).collect::<Vec<_>>(),
            }),
            Some(load) => serde_json::json!({ "state": load.key(), "reason": load.failure() }),
            None => serde_json::json!({ "state": "unasked" }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Param, Shape, number_text, ordered, value_text};
    use serde_json::json;
    use service::model::EntityDetail;

    #[test]
    fn a_typed_number_takes_its_place_among_the_parameter_s_others() {
        use super::typed_value;
        use serde_json::json;
        assert_eq!(typed_value(&[11.0], 0, 12.0, true), json!(12));
        assert_eq!(typed_value(&[11.0], 0, 12.25, true), json!(12.25));
        assert_eq!(typed_value(&[6.0, 36.0], 1, 37.5, false), json!([6, 37.5]));
        assert_eq!(
            typed_value(&[0.0, 0.1, 0.0], 0, -0.2, false),
            json!([-0.2, 0.1, 0])
        );
    }

    #[test]
    fn a_parameter_reads_in_english_in_its_shape() {
        assert_eq!(Param::of("at").unwrap().label, "Position");
        assert_eq!(Param::of("penche").unwrap().shape, Shape::Axes);
        assert_eq!(Param::of("couverture").unwrap().label, "Roof cover");
        assert_eq!(Param::of("matiere_toit"), None);
        assert_eq!(number_text(6.), "6.0");
        assert_eq!(number_text(-0.6), "-0.6");
        assert_eq!(number_text(0.16), "0.16");
        assert_eq!(number_text(4.5), "4.5");
        assert_eq!(value_text(&json!(true)), "Yes");
        assert_eq!(value_text(&json!("chaume")), "chaume");
        let grange: EntityDetail = serde_json::from_value(json!({
            "id": "grange", "name": "La grange", "kind": "maison", "at": [-18, -22],
            "cap": 0.1, "largeur": 10, "h": 4.5, "mur": [0.52, 0.36, 0.24],
            "matiere_toit": "chaume", "matiere_mur": "bois", "repoussoir": false
        }))
        .unwrap();
        let keys: Vec<&str> = ordered(&grange).iter().map(|(key, _)| *key).collect();
        assert_eq!(
            keys,
            [
                "at",
                "cap",
                "h",
                "largeur",
                "mur",
                "matiere_mur",
                "matiere_toit"
            ]
        );
    }
}
