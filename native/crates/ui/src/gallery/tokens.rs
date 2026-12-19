//! The theme tokens section of the gallery: colour roles, status hues, the
//! stage, the type scale, radii, elevation, placeholder fills and the meta
//! separator, all in the active scheme.

use crate::separator::meta_separator;
use crate::theme::{ActiveTheme as _, Elevate as _, Elevation, Status};
use crate::tokens::{ControlSize, loading, radius, space, text};
use crate::{fonts, metrics};
use gpui_kit::{
    AnyElement, App, Div, FontWeight, Hsla, IntoElement, ParentElement as _, SharedString,
    Styled as _, div, relative,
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

fn swatch(label: impl Into<SharedString>, color: Hsla, cx: &App) -> Div {
    let colors = cx.theme().colors;
    div()
        .flex()
        .flex_col()
        .gap(space::XS)
        .child(
            div()
                .size(ControlSize::Large.height())
                .rounded(radius::CONTROL)
                .border_1()
                .border_color(colors.hairline())
                .bg(color),
        )
        .child(
            div()
                .text_size(text::MICRO.0)
                .text_color(colors.text_secondary)
                .child(label.into()),
        )
}

fn grounds(cx: &App) -> Div {
    let colors = cx.theme().colors;
    group("Grounds and ink", cx).child(
        div()
            .flex()
            .flex_wrap()
            .gap(space::LG)
            .child(swatch("surface", colors.surface, cx))
            .child(swatch("raised", colors.raised, cx))
            .child(swatch("overlay", colors.overlay, cx))
            .child(swatch("sidebar", colors.sidebar_tint, cx))
            .child(swatch("hairline", colors.hairline(), cx))
            .child(swatch("placeholder", colors.placeholder(), cx))
            .child(swatch("selected", colors.wash(colors.state.selected), cx))
            .child(swatch(
                "inactive",
                colors.wash(colors.state.selected_inactive),
                cx,
            ))
            .child(swatch("scrim", colors.scrim, cx)),
    )
}

fn hues(cx: &App) -> Div {
    let colors = cx.theme().colors;
    group("Status hues: solid, tint, strong", cx).child(div().flex().gap(space::XL).children(
        Status::ALL.map(|status| {
            let hue = colors.hue(status);
            div()
                .flex()
                .gap(space::SM)
                .child(swatch(format!("{status:?}"), hue.solid, cx))
                .child(
                    div()
                        .size(ControlSize::Large.height())
                        .rounded(radius::PILL)
                        .bg(hue.tint)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(text::SMALL.0)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(hue.strong)
                        .child("Aa"),
                )
                .child(swatch("strong", hue.strong, cx))
        }),
    ))
}

fn stage(cx: &App) -> Div {
    let colors = cx.theme().colors;
    let stage = colors.stage;
    let word = |word: &'static str, color: Hsla| div().text_color(color).child(word);
    group("Stage", cx).child(
        div()
            .w(relative(1.))
            .max_w(metrics::READING_COLUMN)
            .flex()
            .flex_col()
            .gap(space::MD)
            .child(
                div()
                    .text_size(metrics::READING_TEXT.0)
                    .line_height(metrics::READING_TEXT.1)
                    .text_color(colors.text)
                    .child("A reply reads at 15 on 22.5; chrome stays at 13."),
            )
            .child(
                div()
                    .rounded(radius::CARD)
                    .border_1()
                    .border_color(stage.rule)
                    .bg(stage.code_plate)
                    .overflow_hidden()
                    .child(
                        div()
                            .px(space::LG)
                            .py(space::XS)
                            .bg(stage.code_header)
                            .border_b_1()
                            .border_color(stage.code_rule)
                            .text_size(text::SMALL.0)
                            .text_color(colors.text_secondary)
                            .child("rust"),
                    )
                    .child(
                        div()
                            .p(space::LG)
                            .flex()
                            .flex_wrap()
                            .gap(space::SM)
                            .font_family(fonts::MONO)
                            .text_size(text::BODY.0)
                            .child(word("// comment", stage.comment))
                            .child(word("fn", stage.keyword))
                            .child(word("render", stage.function))
                            .child(word("Theme", stage.type_name))
                            .child(word("\"text\"", stage.string))
                            .child(word("42", stage.number))
                            .child(word("- item", stage.list_marker))
                            .child(word("+ added", stage.added))
                            .child(word("- removed", stage.removed))
                            .child(word("link", stage.link)),
                    ),
            )
            .child(
                div().flex().justify_end().child(
                    div()
                        .px(space::LG)
                        .py(space::MD)
                        .rounded(radius::OVERLAY)
                        .bg(stage.bubble)
                        .text_color(colors.text)
                        .child("The person's message"),
                ),
            ),
    )
}

fn type_scale(cx: &App) -> Div {
    let colors = cx.theme().colors;
    let steps = [
        ("Micro 11/14", text::MICRO),
        ("Small 12/16", text::SMALL),
        ("Body 13/18", text::BODY),
        ("Lead 14/21", text::LEAD),
        ("Title 15/20", text::TITLE),
        ("Reading 15/22.5", text::READING),
        ("Headline 17/24", text::HEADLINE),
    ];
    group("Type", cx).child(
        div()
            .flex()
            .flex_col()
            .children(steps.map(|(label, (size, line))| {
                div()
                    .text_size(size)
                    .line_height(line)
                    .text_color(colors.text)
                    .child(label)
            })),
    )
}

fn radii(cx: &App) -> Div {
    let colors = cx.theme().colors;
    let steps = [
        ("control", radius::CONTROL),
        ("track", radius::TRACK),
        ("card", radius::CARD),
        ("overlay", radius::OVERLAY),
        ("dialog", radius::DIALOG),
        ("pill", radius::PILL),
    ];
    group("Radii", cx).child(
        div()
            .flex()
            .gap(space::LG)
            .children(steps.map(|(label, corner)| {
                div()
                    .flex()
                    .flex_col()
                    .gap(space::XS)
                    .child(
                        div()
                            .w(ControlSize::XLarge.height() * 2.)
                            .h(ControlSize::XLarge.height())
                            .rounded(corner)
                            .bg(colors.wash(colors.state.plate))
                            .border_1()
                            .border_color(colors.hairline()),
                    )
                    .child(
                        div()
                            .text_size(text::MICRO.0)
                            .text_color(colors.text_secondary)
                            .child(label),
                    )
            })),
    )
}

fn elevation(cx: &App) -> Div {
    let colors = cx.theme().colors;
    let levels = [
        ("Tooltip", Elevation::Tooltip, radius::CONTROL),
        ("Floating", Elevation::Floating, radius::PILL),
        ("Popover", Elevation::Popover, radius::CARD),
        ("Dialog", Elevation::Dialog, radius::DIALOG),
    ];
    group("Elevation", cx).child(
        div()
            .p(space::XL)
            .bg(colors.surface)
            .rounded(radius::OVERLAY)
            .flex()
            .gap(space::XXL)
            .children(levels.map(|(label, level, corner)| {
                div()
                    .px(space::LG)
                    .py(space::MD)
                    .rounded(corner)
                    .elevated(level, &colors)
                    .text_color(colors.text)
                    .child(label)
            })),
    )
}

fn placeholders(cx: &App) -> Div {
    let colors = cx.theme().colors;
    group("Placeholder and meta line", cx).child(
        div()
            .flex()
            .flex_col()
            .gap(space::MD)
            .children(loading::TRANSCRIPT_BARS.map(|share| {
                div()
                    .w(relative(share))
                    .h(space::LG)
                    .rounded(radius::CONTROL)
                    .bg(colors.placeholder())
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .text_size(text::SMALL.0)
                    .text_color(colors.text_tertiary)
                    .child("main")
                    .child(meta_separator(cx))
                    .child("3 files")
                    .child(meta_separator(cx))
                    .child("2m"),
            ),
    )
}

/// The section: every token group, top to bottom.
pub fn section(cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(space::XXL)
        .child(grounds(cx))
        .child(hues(cx))
        .child(stage(cx))
        .child(type_scale(cx))
        .child(radii(cx))
        .child(elevation(cx))
        .child(placeholders(cx))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::section;
    use crate::Scheme;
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
    fn the_section_paints_every_group_in_both_schemes(cx: &mut TestAppContext) {
        for scheme in [Scheme::Dark, Scheme::Light] {
            testkit::init(cx, scheme);
            let options = Options::new(1100., 1400.).scheme(scheme);
            let mut ui = Harness::mount(cx, options, |_, cx| cx.new(|_| Section));
            let colors = ui.read(|_, cx| cx.theme().colors);
            let fills: Vec<_> = ui
                .paint()
                .into_iter()
                .filter_map(|paint| paint.fill)
                .collect();
            for (role, color) in [
                ("code plate", colors.stage.code_plate),
                ("code header", colors.stage.code_header),
                ("bubble", colors.stage.bubble),
                ("placeholder", colors.placeholder()),
                ("raised surface", colors.overlay),
                ("danger tint", colors.hue(crate::Status::Danger).tint),
            ] {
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
