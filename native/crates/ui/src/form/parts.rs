//! The rows of a section that are layout only: a row of buttons at its end
//! (SET-22) and a row for any content (SET-15).

use crate::tokens::form;
use gpui_kit::{AnyElement, App, IntoElement, ParentElement, RenderOnce, Styled as _, Window, div};

/// The buttons that end a row, such as "Connect" and "Remove" (SET-22):
/// aligned to the row's end, 8 px apart. Each is the caller's [`Button`],
/// which declares its own node; a button that removes something takes the
/// destructive look (the reference draws "Remove" neutral on desktop).
///
/// [`Button`]: crate::Button
#[derive(IntoElement, Default)]
pub struct ButtonRow {
    buttons: Vec<AnyElement>,
}

impl ButtonRow {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for ButtonRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.buttons.extend(elements);
    }
}

impl RenderOnce for ButtonRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_end()
            .gap(form::BUTTON_GAP)
            .min_h(form::ROW_HEIGHT)
            .px(form::ROW_PADDING_X)
            .py(form::ROW_PADDING_Y)
            .children(self.buttons)
    }
}

/// A row for any content, such as a status line or a paragraph (SET-15): the
/// row's box with nothing of its own, no fill and no pointer response.
#[derive(IntoElement, Default)]
pub struct PlainRow {
    children: Vec<AnyElement>,
}

impl PlainRow {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for PlainRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for PlainRow {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(form::ROW_GAP)
            .min_h(form::ROW_HEIGHT)
            .px(form::ROW_PADDING_X)
            .py(form::ROW_PADDING_Y)
            .children(self.children)
    }
}
