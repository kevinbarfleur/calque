//! A titled section of the form: its title, its card of rows with the
//! hairlines between them, and its footer (SET-14, PRM-49).

use super::kinds::Kind;
use super::{ButtonRow, FormRow, Place, PlainRow, PreferenceRow, SelectRow, SwitchRow};
use crate::automation::{Automation as _, Node, Role};
use crate::theme::{ActiveTheme as _, Colors};
use crate::tokens::{form, stroke};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div,
};

/// One row of a section's card. Every row of the form converts into it;
/// [`SectionRow::custom`] takes any other element.
pub struct SectionRow(Box<dyn FnOnce(Place) -> AnyElement>);

impl SectionRow {
    /// Any element as a row of the card. It draws no fill of its own, so
    /// the card's corners need nothing from it.
    pub fn custom(element: impl IntoElement) -> Self {
        let element = element.into_any_element();
        Self(Box::new(move |_| element))
    }

    fn draw(self, place: Place) -> AnyElement {
        (self.0)(place)
    }
}

impl<K: Kind> From<FormRow<K>> for SectionRow {
    fn from(row: FormRow<K>) -> Self {
        Self(Box::new(move |place| row.place(place).into_any_element()))
    }
}

macro_rules! unplaced_rows {
    ($($row:ty),*) => {
        $(impl From<$row> for SectionRow {
            fn from(row: $row) -> Self {
                Self::custom(row)
            }
        })*
    };
}

// These rows draw no fill, so where they sit in the card changes nothing.
unplaced_rows!(SwitchRow, SelectRow, PreferenceRow, ButtonRow, PlainRow);

/// A titled card of rows. See the [module documentation](super).
#[derive(IntoElement)]
pub struct FormSection {
    id: SharedString,
    label: SharedString,
    title: Option<SharedString>,
    footer: Option<SharedString>,
    rows: Vec<SectionRow>,
}

impl FormSection {
    /// `id` is the automation id, such as `settings.server`; `label` names
    /// the section to automation, and is drawn with [`Self::titled`].
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            title: None,
            footer: None,
            rows: Vec::new(),
        }
    }

    /// Draws the label as the section's title.
    pub fn titled(mut self) -> Self {
        self.title = Some(self.label.clone());
        self
    }

    /// A title other than the label.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// A note under the card, such as what a setting changes.
    pub fn footer(mut self, footer: impl Into<SharedString>) -> Self {
        self.footer = Some(footer.into());
        self
    }

    pub fn row(mut self, row: impl Into<SectionRow>) -> Self {
        self.rows.push(row.into());
        self
    }

    pub fn rows<R: Into<SectionRow>>(mut self, rows: impl IntoIterator<Item = R>) -> Self {
        self.rows.extend(rows.into_iter().map(Into::into));
        self
    }

    /// Whether the section draws anything: a row, a title or a footer.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.title.is_none() && self.footer.is_none()
    }
}

/// The hairline between two rows, from the separator inset to the card's
/// trailing edge (PRM-49).
fn separator(colors: &Colors) -> Div {
    div()
        .flex_none()
        .h(stroke::HAIRLINE)
        .ml(form::SEPARATOR_INSET)
        .bg(colors.hairline())
}

/// A line of the section's own text: its title or its footer.
fn note(text: SharedString, (size, line): (gpui_kit::Pixels, gpui_kit::Pixels)) -> Div {
    div()
        .px(form::TITLE_INSET)
        .text_size(size)
        .line_height(line)
        .child(text)
}

impl RenderOnce for FormSection {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        // Nothing to show: no room taken either, so a column's gaps close.
        if self.is_empty() {
            return div().hidden().into_any_element();
        }
        let colors = cx.theme().colors;
        let count = self.rows.len();
        let card = (count > 0).then(|| {
            let mut card = div()
                .flex()
                .flex_col()
                .rounded(form::RADIUS)
                .bg(colors.wash(colors.state.plate));
            for (index, row) in self.rows.into_iter().enumerate() {
                if index > 0 {
                    card = card.child(separator(&colors));
                }
                card = card.child(row.draw(Place::of(index, count)));
            }
            card
        });
        let id = self.id;
        div()
            .flex()
            .flex_col()
            .gap(form::SECTION_GAP)
            .when_some(self.title, |section, title| {
                section.child(
                    note(title.clone(), form::TITLE)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text_secondary)
                        .automation(Node::new(format!("{id}.title"), Role::Heading, title)),
                )
            })
            .children(card)
            .when_some(self.footer, |section, footer| {
                section.child(
                    note(footer.clone(), form::FOOTER)
                        .text_color(colors.text_secondary)
                        .automation(Node::new(format!("{id}.footer"), Role::Text, footer)),
                )
            })
            .automation(Node::new(id, Role::List, self.label))
            .into_any_element()
    }
}
