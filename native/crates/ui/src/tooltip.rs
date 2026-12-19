//! The small label that names a control under the pointer.

use crate::fonts;
use crate::theme::{ActiveTheme as _, Elevate as _, Elevation};
use crate::tokens::{radius, text, tooltip as geometry};
use gpui_kit::{
    AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div,
};

pub struct Tooltip {
    text: SharedString,
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        // The outer margin keeps the label clear of the pointer and the control.
        div().p(geometry::OFFSET).child(
            div()
                .px(geometry::PADDING_X)
                .py(geometry::PADDING_Y)
                .rounded(radius::CONTROL)
                .elevated(Elevation::Tooltip, &colors)
                .font_family(fonts::SANS)
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(colors.text)
                .child(self.text.clone()),
        )
    }
}

/// A tooltip builder for an element's `tooltip` method.
pub fn tooltip(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| cx.new(|_| Tooltip { text: text.clone() }).into()
}
