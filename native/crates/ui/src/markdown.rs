//! The transcript's Markdown on our own type scale, and the Copy control of
//! a reply and of a code block (F-102: TRP-11, TRP-12, TRC-20; 10-gaps 8).
//!
//! # The style hook
//!
//! The toolkit's Markdown view takes a whole style (`gpui-base`
//! `TextViewStyle`): colours, a style refinement per heading level, the
//! code block's, inline code's, the table's, and the gap between blocks
//! (verified in `gpui-base-0.13.0/src/text/style.rs` and `node.rs`, where
//! each heading's refinement is applied over its defaults). The component
//! layer's compatibility style only sets a heading's size, so ours is built
//! on the base view, [`style`], from our colours and [`markdown`] tokens.
//!
//! # Scale (TRP-12)
//!
//! | Element | Size / line | Other |
//! | --- | --- | --- |
//! | Body | 15 / 22.5 | the text ink |
//! | Heading 1 to 6 | 21/28, 19/25, 17/23, 15/21, 15/21, 14/19 | weight 600; 6, 4, 4, 4, 2, 2 under; the sixth dim |
//! | Between blocks | 16 | |
//! | Inline code | 13.5 | mono, the code plate, padding 0 by 4, radius 5 |
//! | Code block | 13 / 19 | mono, the code plate, radius 8 |
//! | Table | 14 / 20 | its head on the code header |
//! | Link | body | the stage's link ink |
//!
//! Colours are the stage's (F-011): the code plate, the rule, the link, the
//! code header; the selection is the pressed plate wash.
//!
//! # Copy
//!
//! [`CopyButton`]: a small ghost icon button, Copy, then a check and
//! "Copied" while the caller says the copy holds (2 s, F-032). It shows
//! when its owner is under the pointer ([`CopyButton::revealed`]), while it
//! has the keyboard, and while it says Copied; otherwise it fades out
//! (the hover timings), staying in place so nothing moves.
//!
//! # Automation
//!
//! The Markdown view's own text is read through its owner's node. A Copy
//! button is a button with its caller's id, named "Copy" or "Copied", with
//! the command it runs.

use crate::focus;
use crate::fonts;
use crate::icon::{Glyph, IconButton, IconButtonVariant, IconName};
use crate::motion;
use crate::theme::{ActiveTheme as _, Colors, Scheme, mix};
use crate::tokens::{ControlSize, markdown};
use gpui_kit::base::TextView;
use gpui_kit::base::motion::transition;
use gpui_kit::base::text::CodeBlock;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, HighlightStyle, IntoElement,
    ParentElement as _, RenderOnce, SharedString, StyleRefinement, Styled as _, Window, div, rems,
    transparent_black,
};
use std::rc::Rc;
use std::sync::Arc;

/// The Markdown style of the transcript, in `colors`. See the module
/// documentation.
pub fn style(colors: &Colors, scheme: Scheme) -> gpui_kit::base::TextViewStyle {
    let stage = colors.stage;
    let dim = colors.text_secondary;
    let heading = move |level: u8| {
        let index = usize::from(level.clamp(1, 6) - 1);
        let (size, line) = markdown::HEADINGS[index];
        let mut refinement = StyleRefinement::default()
            .text_size(size)
            .line_height(line)
            .font_weight(FontWeight::SEMIBOLD)
            // The block before leaves the gap the reference's top margin
            // collapses into.
            .pt(gpui_kit::Pixels::ZERO)
            .pb(markdown::HEADING_BOTTOM[index]);
        if level >= 6 {
            refinement = refinement.text_color(dim);
        }
        refinement
    };
    // Our mono face, its ligatures off, so code reads as written (`--`
    // stays two hyphens).
    let code_block = StyleRefinement::default()
        .bg(stage.code_plate)
        .font_family(fonts::MONO)
        .font_features(fonts::as_written())
        .text_size(markdown::CODE.0)
        .line_height(markdown::CODE.1)
        .rounded(markdown::CODE_RADIUS);
    let inline_code = StyleRefinement::default()
        .font_family(fonts::MONO)
        .font_features(fonts::as_written())
        .text_size(markdown::INLINE_CODE)
        .px(markdown::INLINE_PADDING_X)
        .rounded(markdown::INLINE_RADIUS)
        .bg(stage.code_plate);
    let table = StyleRefinement::default()
        .text_size(markdown::TABLE.0)
        .line_height(markdown::TABLE.1)
        .rounded(markdown::CODE_RADIUS);
    let table_head = StyleRefinement::default()
        .bg(stage.code_header)
        .text_color(colors.text);
    gpui_kit::base::TextViewStyle::default()
        .with_foreground(colors.text)
        .with_muted_foreground(colors.text_secondary)
        .with_link(stage.link)
        .with_link_hover(mix(stage.link, colors.text, colors.status_strong))
        .with_selection(colors.wash(colors.state.plate_pressed))
        // Each surface paints its own plate: the toolkit lays the code
        // background under a code block's corner control too, which would
        // show as a second, lighter plate under a faded Copy.
        .with_code_background(transparent_black())
        .with_border(stage.rule)
        .with_paragraph_gap(rems(markdown::BLOCK_GAP_REMS))
        .with_heading(heading)
        .with_code_block(code_block)
        // Inline code's plate is its box's, not a highlight under the text.
        .with_inline_code(HighlightStyle::default())
        .with_inline_code_style(inline_code)
        .with_table(table)
        .with_table_head(table_head)
        .with_dark(scheme == Scheme::Dark)
}

/// Called with a link's address when it is clicked.
pub type LinkHandler = Arc<dyn Fn(&SharedString, &mut Window, &mut App) + Send + Sync>;
/// Builds the control in a code block's corner.
pub type CodeActions = Arc<dyn Fn(&CodeBlock, &mut Window, &mut App) -> AnyElement + Send + Sync>;

/// A reply's, or a message's, Markdown on our scale. See the module
/// documentation.
#[derive(IntoElement)]
pub struct ChatMarkdown {
    id: ElementId,
    source: SharedString,
    raw_html: bool,
    on_link: Option<LinkHandler>,
    code_actions: Option<CodeActions>,
}

impl ChatMarkdown {
    /// `id` names the view's state: the same text keeps the same id.
    pub fn new(id: impl Into<ElementId>, source: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            raw_html: true,
            on_link: None,
            code_actions: None,
        }
    }

    /// Whether raw HTML is read as HTML; off, it shows as written.
    pub fn raw_html(mut self, raw_html: bool) -> Self {
        self.raw_html = raw_html;
        self
    }

    /// Asked to open a link, in place of the toolkit's opener, which would
    /// hand any address to the system (TRP-11).
    pub fn on_link(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + Send + Sync + 'static,
    ) -> Self {
        self.on_link = Some(Arc::new(handler));
        self
    }

    /// The control in each code block's corner, such as its Copy.
    pub fn code_actions(
        mut self,
        actions: impl Fn(&CodeBlock, &mut Window, &mut App) -> AnyElement + Send + Sync + 'static,
    ) -> Self {
        self.code_actions = Some(Arc::new(actions));
        self
    }
}

impl RenderOnce for ChatMarkdown {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let mut view = TextView::markdown(self.id, self.source)
            .style(style(&theme.colors, theme.scheme))
            .selectable(true)
            .markdown_raw_html(self.raw_html);
        // Without a handler, a link opens nothing rather than anything.
        let on_link = self.on_link;
        view = view.on_link_click(move |url, _, window, cx| {
            if let Some(open) = &on_link {
                open(url, window, cx);
            }
        });
        if let Some(actions) = self.code_actions {
            view = view.code_block_actions(move |block, window, cx| actions(block, window, cx));
        }
        div()
            .min_w_0()
            .text_size(markdown::BODY.0)
            .line_height(markdown::BODY.1)
            .text_color(theme.colors.text)
            .child(view)
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What a Copy button says.
pub const COPY: &str = "Copy";
pub const COPIED: &str = "Copied";

/// The Copy of a reply or of a code block. See the module documentation.
#[derive(IntoElement)]
pub struct CopyButton {
    id: SharedString,
    copied: bool,
    revealed: bool,
    command: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl CopyButton {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            copied: false,
            revealed: false,
            command: None,
            on_click: None,
        }
    }

    /// The copy holds: a check and "Copied".
    pub fn copied(mut self, copied: bool) -> Self {
        self.copied = copied;
        self
    }

    /// Its owner is under the pointer: it shows.
    pub fn revealed(mut self, revealed: bool) -> Self {
        self.revealed = revealed;
        self
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for CopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(self.id.clone());
        let focused = focus::handle(&id, window, cx).is_focused(window);
        let shown = self.revealed || self.copied || focused;
        let opacity = transition(
            (id, "shown"),
            if shown { 1. } else { 0. },
            if shown {
                motion::hover_in()
            } else {
                motion::hover_out()
            },
            window,
            cx,
        );
        let (face, label) = if self.copied {
            (IconName::Check, COPIED)
        } else {
            (IconName::Copy, COPY)
        };
        let click = self.on_click;
        let button = IconButton::new(self.id, face, label)
            .variant(IconButtonVariant::Ghost)
            .size(ControlSize::Small)
            .glyph(Glyph::ROW)
            .when_some(self.command, |button, command| button.command(command))
            .on_click(move |event, window, cx| {
                if let Some(click) = &click {
                    click(event, window, cx);
                }
            });
        div().flex_none().opacity(opacity).child(button)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_is_ours() {
        for (colors, scheme) in [
            (Colors::dark(), Scheme::Dark),
            (Colors::light(), Scheme::Light),
        ] {
            let style = style(&colors, scheme);
            let sizes: Vec<_> = (1..=6)
                .map(|level| {
                    let heading = style.heading(level);
                    (heading.text.font_size, heading.text.line_height)
                })
                .collect();
            let expected: Vec<_> = markdown::HEADINGS
                .iter()
                .map(|(size, line)| (Some((*size).into()), Some((*line).into())))
                .collect();
            assert_eq!(sizes, expected);
            assert_eq!(
                style.heading(1).text.font_weight,
                Some(FontWeight::SEMIBOLD)
            );
            assert_eq!(style.heading(6).text.color, Some(colors.text_secondary));
            assert_eq!(style.heading(5).text.color, None);
            assert_eq!(
                style.code_block().text.font_size,
                Some(markdown::CODE.0.into())
            );
            assert_eq!(
                style.code_block().text.line_height,
                Some(markdown::CODE.1.into())
            );
            // Code reads as written: no ligature eats the space of ` --`.
            assert_eq!(
                style.code_block().text.font_features,
                Some(fonts::as_written())
            );
            assert_eq!(
                style.inline_code_style().text.font_features,
                Some(fonts::as_written())
            );
            assert_eq!(style.foreground(), colors.text);
            assert_eq!(style.link(), colors.stage.link);
            assert_eq!(
                style.code_block().background,
                Some(colors.stage.code_plate.into())
            );
            assert_eq!(style.code_background(), transparent_black());
            assert_eq!(style.paragraph_gap(), rems(markdown::BLOCK_GAP_REMS));
            assert_eq!(style.is_dark(), scheme == Scheme::Dark);
        }
        assert_eq!(markdown::BODY, (gpui_kit::px(15.), gpui_kit::px(22.5)));
    }
}
