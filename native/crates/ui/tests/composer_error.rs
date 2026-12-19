//! The composer's error line as a person meets it: a short reason shows
//! whole, a long one is cut at the line's width and faded, its tooltip
//! holds the whole text, and the pointer selects all of it, cut or not.

use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, MouseButton, Render, SharedString, TestAppContext, Window, div, point, px,
};
use ui::automation::Role;
use ui::metrics::COMPOSER_ERROR_WIDTH;
use ui::testkit::{Harness, Options};
use ui::{ActiveTheme as _, ComposerError};

const LINE: &str = "probe.error";
const SHORT: &str = "The agent was not stopped.";
const LONG: &str = "The message was not sent: OpenCode answered with an error.";

struct Probe {
    text: SharedString,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .p(ui::tokens::space::XL)
            .bg(cx.theme().colors.surface)
            .child(ComposerError::new(LINE, self.text.clone()))
    }
}

fn mount(cx: &TestAppContext, text: &str) -> Harness<Probe> {
    let text = SharedString::from(text.to_string());
    Harness::mount(cx, Options::new(640., 120.), move |_, cx| {
        cx.new(|_| Probe { text: text.clone() })
    })
}

fn selected(ui: &mut Harness<Probe>) -> String {
    let window = ui.window();
    ui.cx()
        .update_window(window, |_, window, cx: &mut App| {
            gpui_kit::base::TextSelection::selected_text(window, cx).to_string()
        })
        .unwrap()
}

/// Drags from the line's start to `past` pixels beyond its end.
fn drag_across(ui: &mut Harness<Probe>, past: f32) {
    let bounds = ui.find(LINE).bounds;
    let middle = bounds.y + bounds.height / 2.;
    let start = point(px(bounds.x + 1.), px(middle));
    let end = point(px(bounds.x + bounds.width + past), px(middle));
    ui.drag(start, end);
    ui.mouse_up(end, MouseButton::Left);
}

#[gpui_kit::test]
fn a_short_reason_shows_whole(cx: &mut TestAppContext) {
    let mut ui = mount(cx, SHORT);
    let line = ui.find(LINE);
    assert_eq!((line.role, &*line.label), (Role::Status, SHORT));
    assert_eq!(line.value.as_deref(), Some("whole"));
    assert_eq!(line.description.as_deref(), Some(SHORT));
    assert!(line.bounds.width < COMPOSER_ERROR_WIDTH.as_f32());
    assert_eq!(
        line.bounds.height,
        ui::metrics::COMPOSER_ERROR_TEXT.1.as_f32()
    );
}

#[gpui_kit::test]
fn a_long_reason_is_cut_at_the_line_s_width_with_its_whole_text_as_tooltip(
    cx: &mut TestAppContext,
) {
    let mut ui = mount(cx, LONG);
    let line = ui.find(LINE);
    assert_eq!(line.value.as_deref(), Some("cut"));
    assert_eq!(line.bounds.width, COMPOSER_ERROR_WIDTH.as_f32());
    assert_eq!(&*line.label, LONG);
    assert_eq!(line.description.as_deref(), Some(LONG));
    assert_eq!(ComposerError::new(LINE, LONG).tooltip_text().as_ref(), LONG);
}

#[gpui_kit::test]
fn the_pointer_selects_the_whole_reason_even_cut(cx: &mut TestAppContext) {
    let mut ui = mount(cx, LONG);
    drag_across(&mut ui, 300.);
    assert_eq!(selected(&mut ui), LONG);

    let mut ui = mount(cx, SHORT);
    drag_across(&mut ui, 40.);
    assert_eq!(selected(&mut ui), SHORT);
}
