//! The icons section of the gallery: every glyph use at its size and line,
//! the registry's meanings, and the marks drawn from fills (dots, the send
//! disc and the stop square, the selection disc, the effort pie, the count
//! badge), then the model marks of chat rows, in the active scheme.

use crate::glyphs::{CheckDisc, CountBadge, Dot, DotKind, EffortPie};
use crate::icon::{Glyph, IconButton, IconButtonVariant, IconName, Symbol};
use crate::model_mark::ModelMark;
use crate::theme::{ActiveTheme as _, Status};
use crate::tokens::{dot, space, text};
use gpui_kit::{
    AnyElement, App, Div, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _,
    div,
};

fn heading(title: &'static str, cx: &App) -> Div {
    div()
        .text_size(text::SMALL.0)
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().colors.text_tertiary)
        .child(title)
}

fn group(title: &'static str, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(space::MD)
        .child(heading(title, cx))
}

fn caption(label: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(text::MICRO.0)
        .text_color(cx.theme().colors.text_secondary)
        .child(label.into())
}

fn labelled(label: impl Into<SharedString>, item: impl IntoElement, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(space::XS)
        .child(div().h(space::XXL).flex().items_center().child(item))
        .child(caption(label, cx))
}

/// The glyphs each use is shown with.
const SAMPLES: [IconName; 6] = [
    IconName::Search,
    IconName::SquarePen,
    IconName::Paperclip,
    IconName::Terminal,
    IconName::ChevronDown,
    IconName::Check,
];

fn uses(cx: &App) -> Div {
    let ink = cx.theme().colors.text;
    let uses = [
        ("Control", Glyph::CONTROL),
        ("Composer", Glyph::COMPOSER),
        ("Chip", Glyph::CHIP),
        ("Header", Glyph::HEADER),
        ("Row", Glyph::ROW),
        ("Menu", Glyph::MENU),
        ("Check", Glyph::CHECK),
        ("Status", Glyph::STATUS),
    ];
    group("Glyph uses: size and line in pixels", cx).child(
        div()
            .flex()
            .flex_col()
            .gap(space::SM)
            .children(uses.map(|(name, glyph)| {
                div()
                    .flex()
                    .items_center()
                    .gap(space::LG)
                    // Wide enough for the longest, "Composer 16 / 1.000", on one line.
                    .child(div().w(space::XXL * 5.).flex_none().child(caption(
                        format!(
                            "{name} {} / {:.3}",
                            glyph.size.as_f32(),
                            glyph.line.as_f32()
                        ),
                        cx,
                    )))
                    .children(SAMPLES.map(|name| glyph.icon(name, ink)))
            })),
    )
}

fn symbols(cx: &App) -> Div {
    let ink = cx.theme().colors.text;
    group("Meanings", cx).child(div().flex().flex_wrap().gap(space::LG).children(
        Symbol::ALL.map(|symbol| labelled(symbol.label(), Glyph::CONTROL.face(symbol, ink), cx)),
    ))
}

fn dots(cx: &App) -> Div {
    group("Dots: small, medium, large", cx).child(div().flex().gap(space::XL).children(
        DotKind::ALL.map(|kind| {
            labelled(
                kind.label(),
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .child(Dot::new(kind).size(dot::SMALL))
                    .child(Dot::new(kind).size(dot::MEDIUM))
                    .child(Dot::new(kind).size(dot::LARGE)),
                cx,
            )
        }),
    ))
}

fn send_and_stop(cx: &App) -> Div {
    let solid = |id: &'static str, symbol: Symbol| {
        IconButton::new(format!("gallery.icons.{id}"), symbol, symbol.label())
            .variant(IconButtonVariant::Solid)
    };
    group("Send and stop", cx).child(
        div()
            .flex()
            .gap(space::XL)
            .child(labelled("Send", solid("send", Symbol::Send), cx))
            .child(labelled(
                "Nothing to send",
                solid("send-off", Symbol::Send).disabled(true),
                cx,
            ))
            .child(labelled("Stop", solid("stop", Symbol::Stop), cx))
            .child(labelled(
                "Send to the running agent",
                IconButton::new(
                    "gallery.icons.send-running",
                    Symbol::Send,
                    "Send to the running agent",
                ),
                cx,
            )),
    )
}

fn selection(cx: &App) -> Div {
    let colors = cx.theme().colors;
    group("Selection", cx).child(
        div()
            .flex()
            .gap(space::XL)
            .child(labelled("Not picked", CheckDisc::new(false), cx))
            .child(labelled("Picked", CheckDisc::new(true), cx))
            .child(labelled(
                "Single choice",
                Glyph::CHECK.icon(IconName::Check, colors.text),
                cx,
            )),
    )
}

fn pies(cx: &App) -> Div {
    let ink = cx.theme().colors.text;
    group("Effort pie: one row per number of levels", cx).child(
        div()
            .flex()
            .flex_col()
            .gap(space::SM)
            .children((1..=6).map(|levels| {
                div()
                    .flex()
                    .items_center()
                    .gap(space::MD)
                    .child(div().w(space::XXL * 2.).child(caption(
                        match levels {
                            1 => "1 level".to_string(),
                            levels => format!("{levels} levels"),
                        },
                        cx,
                    )))
                    .children((0..=levels).map(move |filled| EffortPie::new(levels, filled, ink)))
            })),
    )
}

/// The model marks of chat rows (F-053): a brand per provider, each
/// effort, no effort, and a provider no brand claims.
fn model_marks(cx: &App) -> Div {
    let marks: [(&str, &str, &str, &str, Option<&str>); 8] = [
        (
            "claude",
            "Claude, high",
            "claude-agent",
            "opus",
            Some("high"),
        ),
        (
            "openai",
            "OpenAI, max",
            "openai",
            "gpt-6.2-sol",
            Some("max"),
        ),
        (
            "google",
            "Google, xhigh",
            "google",
            "gemini-3-pro",
            Some("xhigh"),
        ),
        (
            "deepseek",
            "DeepSeek, low",
            "opencode",
            "deepseek-v4.1-flash-free",
            Some("low"),
        ),
        (
            "meta",
            "Meta, minimal",
            "opencode",
            "muse-ember-1.1-free",
            Some("minimal"),
        ),
        ("opencode", "No effort", "opencode", "big-pickle", None),
        (
            "custom",
            "Not a level",
            "claude-agent",
            "sonnet",
            Some("fast"),
        ),
        (
            "unknown",
            "Unknown provider",
            "acme-labs",
            "spark-2",
            Some("medium"),
        ),
    ];
    group("Model marks: provider, model, effort", cx).child(div().flex().gap(space::XL).children(
        marks.map(|(key, label, provider, model, variant)| {
            labelled(
                label,
                ModelMark::new(format!("gallery.icons.mark.{key}"), provider, model)
                    .variant(variant)
                    .agent(Some("build")),
                cx,
            )
        }),
    ))
}

fn badges(cx: &App) -> Div {
    group("Count badge", cx).child(
        div()
            .flex()
            .items_center()
            .gap(space::LG)
            .child(CountBadge::new(1))
            .child(CountBadge::new(12))
            .child(CountBadge::new(99))
            .child(CountBadge::new(120))
            .child(CountBadge::new(3).tone(Status::Waiting)),
    )
}

/// The section: uses, meanings, then the marks.
pub fn section(cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(space::XXL)
        .child(uses(cx))
        .child(symbols(cx))
        .child(dots(cx))
        .child(send_and_stop(cx))
        .child(selection(cx))
        .child(pies(cx))
        .child(model_marks(cx))
        .child(badges(cx))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::section;
    use crate::Scheme;
    use crate::glyphs::DotKind;
    use crate::testkit::{self, Harness, Options};
    use crate::theme::ActiveTheme as _;
    use gpui_kit::{AppContext as _, Context, IntoElement, Render, TestAppContext, Window};

    struct Section;

    impl Render for Section {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            section(cx)
        }
    }

    #[gpui_kit::test]
    fn the_section_paints_every_mark_in_both_schemes(cx: &mut TestAppContext) {
        for scheme in [Scheme::Dark, Scheme::Light] {
            testkit::init(cx, scheme);
            let options = Options::new(900., 1400.).scheme(scheme);
            let mut ui = Harness::mount(cx, options, |_, cx| cx.new(|_| Section));
            let colors = ui.read(|_, cx| cx.theme().colors);
            let tree = ui.frame();
            tree.assert_no_conflicts();
            assert_eq!(tree.unlabeled().count(), 0);
            assert_eq!(tree.expect("gallery.icons.stop").label, "Stop");
            assert!(tree.expect("gallery.icons.send-off").states.disabled);
            assert_eq!(
                tree.expect("gallery.icons.mark.claude").label,
                "Opus, High, Build agent"
            );
            assert_eq!(
                tree.expect("gallery.icons.mark.opencode").label,
                "Big Pickle, Build agent"
            );
            let fills: Vec<_> = ui
                .paint()
                .into_iter()
                .filter_map(|paint| paint.fill)
                .collect();
            let mut expected = vec![
                ("stop ink", colors.primary_ink),
                ("send disc", colors.primary),
                ("quiet send", colors.wash(colors.state.plate)),
                ("badge", colors.wash(colors.state.track)),
            ];
            expected.extend(DotKind::ALL.map(|kind| (kind.label(), kind.color(&colors))));
            for (role, color) in expected {
                assert!(
                    fills
                        .iter()
                        .any(|fill| testkit::same_color(*fill, color, 0.001)),
                    "{scheme:?}: no {role} painted"
                );
            }
        }
    }
}
