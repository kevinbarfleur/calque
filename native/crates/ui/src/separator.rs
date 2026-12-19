//! The meta separator: a short upright rule between facts on one line, such
//! as a branch and a file count. The row's gap spaces it.
//!
//! Anatomy: one hairline-coloured rule, 1 by 10, centred on the line, never
//! shrinking. It is decoration: it names nothing and takes no input, so it
//! has no automation node and no states.

use crate::theme::ActiveTheme as _;
use crate::tokens::separator;
use gpui_kit::{App, Div, Styled as _, div};

pub fn meta_separator(cx: &App) -> Div {
    div()
        .flex_none()
        .self_center()
        .w(separator::META_WIDTH)
        .h(separator::META_HEIGHT)
        .bg(cx.theme().colors.hairline())
}

#[cfg(test)]
mod tests {
    use super::meta_separator;
    use crate::automation::{Automation as _, Node, Role};
    use crate::testkit::{self, Harness, Options};
    use crate::theme::ActiveTheme as _;
    use crate::tokens::space;
    use gpui_kit::{
        AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _,
        TestAppContext, Window, div, point, px,
    };

    struct Line;

    impl Render for Line {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let colors = cx.theme().colors;
            div().size_full().bg(colors.surface).child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .h(px(20.))
                    .child("main")
                    .child(meta_separator(cx))
                    .child("3 files")
                    .automation(Node::new("line", Role::Text, "main, 3 files")),
            )
        }
    }

    #[gpui_kit::test]
    fn the_separator_is_a_centred_hairline_one_by_ten(cx: &mut TestAppContext) {
        testkit::init(cx, crate::Scheme::Dark);
        let mut ui = Harness::mount(cx, Options::new(200., 40.), |_, cx| cx.new(|_| Line));
        let colors = ui.read(|_, cx| cx.theme().colors);
        let rule = ui
            .paint()
            .into_iter()
            .find(|paint| {
                paint
                    .fill
                    .is_some_and(|fill| testkit::same_color(fill, colors.hairline(), 0.001))
            })
            .expect("the separator paints its rule");
        let bounds = rule.bounds;
        assert_eq!((bounds.width, bounds.height), (1., 10.));
        // Centred on the 20 px line.
        assert_eq!(bounds.y, 5.);
        let middle = point(px(bounds.x + 0.5), px(bounds.y + 5.));
        assert!(testkit::same_color(
            ui.fill_at(middle),
            crate::theme::over(colors.hairline(), colors.surface),
            0.01
        ));
    }
}
