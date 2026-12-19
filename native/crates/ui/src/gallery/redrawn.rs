//! The redrawn glyphs section of the gallery (F-013): each glyph we draw
//! ourselves beside the bundled file it replaces, at each of its uses, then
//! the pane tab glyphs side by side, so the redraw is judged in its set.

use crate::automation::{Automation as _, Node, Role};
use crate::icon::{Glyph, IconName, Symbol, document, redrawn};
use crate::theme::ActiveTheme as _;
use crate::tokens::{space, text};
use gpui_kit::{
    AnyElement, App, Div, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _,
    div, svg,
};

/// The uses a redrawn glyph is compared at.
const USES: [(&str, Glyph); 3] = [
    ("header", Glyph::HEADER),
    ("row", Glyph::ROW),
    ("control", Glyph::CONTROL),
];

/// The pane tabs, drawn together.
const TABS: [Symbol; 3] = [Symbol::Chat, Symbol::Terminal, Symbol::Changes];

fn heading(title: &'static str, cx: &App) -> Div {
    div()
        .text_size(text::SMALL.0)
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().colors.text_tertiary)
        .child(title)
}

fn caption(label: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(text::MICRO.0)
        .text_color(cx.theme().colors.text_secondary)
        .child(label.into())
}

/// The file name a glyph is known by, such as `message-square`.
fn file_name(name: IconName) -> String {
    let path = name.path();
    let file = path.rsplit('/').next().unwrap_or_default();
    file.trim_end_matches(".svg").to_string()
}

/// A drawn glyph in a node of its own, so its bounds can be read.
fn glyph(id: String, label: String, bytes: Option<&[u8]>, size: Glyph, cx: &App) -> Div {
    let ink = cx.theme().colors.text;
    let mark = svg().size(size.size).flex_none().text_color(ink);
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(space::XS)
        .child(
            div().h(space::XXL).flex().items_center().child(
                div()
                    .flex_none()
                    .child(match bytes {
                        Some(bytes) => mark.data(bytes),
                        None => mark,
                    })
                    .automation(Node::new(id, Role::Text, label.clone())),
            ),
        )
        .child(caption(label, cx))
}

fn comparison(name: IconName, cx: &App) -> Div {
    let file = file_name(name);
    div()
        .flex()
        .items_center()
        .gap(space::LG)
        .child(div().w(space::XXL * 4.).child(caption(file.clone(), cx)))
        .children(USES.iter().flat_map(|(use_name, use_)| {
            let size = use_.size.as_f32();
            let bundled = redrawn::bundled(name, *use_);
            let ours = document(name, *use_);
            [
                glyph(
                    format!("gallery.redrawn.{file}.{use_name}.bundled"),
                    format!("{size} bundled"),
                    bundled.as_deref(),
                    *use_,
                    cx,
                ),
                glyph(
                    format!("gallery.redrawn.{file}.{use_name}.ours"),
                    format!("{size} ours"),
                    ours.as_deref(),
                    *use_,
                    cx,
                ),
            ]
        }))
}

fn tabs(cx: &App) -> Div {
    let ink = cx.theme().colors.text;
    div()
        .flex()
        .flex_col()
        .gap(space::SM)
        .children(USES.iter().map(|(use_name, use_)| {
            div()
                .flex()
                .items_center()
                .gap(space::LG)
                .child(
                    div()
                        .w(space::XXL * 4.)
                        .child(caption(format!("{} px", use_.size.as_f32()), cx)),
                )
                .children(TABS.map(|symbol| {
                    div()
                        .flex_none()
                        .child(use_.face(symbol, ink))
                        .automation(Node::new(
                            format!("gallery.redrawn.tabs.{use_name}.{}", symbol.label()),
                            Role::Text,
                            symbol.label(),
                        ))
                }))
        }))
}

/// The section: each redrawn glyph against the bundled file, then the tabs.
pub fn section(cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(space::XXL)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::MD)
                .child(heading(
                    "Redrawn glyphs: bundled, then ours, at each use",
                    cx,
                ))
                .children(redrawn::names().map(|name| comparison(name, cx))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(space::MD)
                .child(heading("Pane tabs: Chat, Terminal, Changes", cx))
                .child(tabs(cx)),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{TABS, USES, section};
    use crate::Scheme;
    use crate::testkit::{self, Harness, Options};
    use gpui_kit::{AppContext as _, Context, IntoElement, Render, TestAppContext, Window};

    struct Section;

    impl Render for Section {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            section(cx)
        }
    }

    #[gpui_kit::test]
    fn the_section_draws_both_drawings_at_each_use_in_both_schemes(cx: &mut TestAppContext) {
        for scheme in [Scheme::Dark, Scheme::Light] {
            testkit::init(cx, scheme);
            let options = Options::new(900., 600.).scheme(scheme);
            let mut ui = Harness::mount(cx, options, |_, cx| cx.new(|_| Section));
            let tree = ui.frame();
            tree.assert_no_conflicts();
            for (use_name, use_) in USES {
                for drawing in ["bundled", "ours"] {
                    let id = format!("gallery.redrawn.message-square.{use_name}.{drawing}");
                    let bounds = tree.expect(&id).bounds;
                    assert_eq!(
                        (bounds.width, bounds.height),
                        (use_.size.as_f32(), use_.size.as_f32()),
                        "{scheme:?}: {id}"
                    );
                }
                for symbol in TABS {
                    let id = format!("gallery.redrawn.tabs.{use_name}.{}", symbol.label());
                    assert_eq!(tree.expect(&id).bounds.width, use_.size.as_f32());
                }
            }
        }
    }
}
