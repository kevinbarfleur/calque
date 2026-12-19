//! Gallery section: the loader and the skeletons.
//!
//! The loader at its three sizes, the transcript and pending-chat skeletons,
//! a card-sized loading surface, a region that loads on demand and
//! crossfades to its content, and a region already showing its slow notice.
//! Everything appears 200 ms after it is first drawn. Reduced motion is
//! switched in the motion section; the comet and the sheen also rest while
//! the gallery window is in the background. Every part is an automation node
//! `gallery.loading.<part>`.

use crate::automation::{Automation as _, Node, Role};
use crate::theme::ActiveTheme as _;
use crate::tokens::{glyph, loading, radius, space, text};
use crate::{Button, Loader, LoadingRegion, LoadingSurface, PlaceholderLines};
use gpui_kit::{
    App, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight, IntoElement,
    ParentElement as _, Pixels, Render, Size, Styled as _, Window, div, px, size,
};

/// The width of the labels' column. A gallery measure, not a token.
const LABEL: Pixels = px(160.);
/// The card the loading surface stands in for. A gallery measure.
const CARD: Size<Pixels> = size(px(240.), px(120.));
/// The box the loading regions fill. A gallery measure.
const REGION: Size<Pixels> = size(px(400.), px(200.));

pub struct LoadingSection {
    loading: bool,
    retries: usize,
}

impl LoadingSection {
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            loading: false,
            retries: 0,
        })
    }
}

fn row(label: &'static str, cx: &App) -> Div {
    div().flex().items_start().gap(space::LG).child(
        div()
            .w(LABEL)
            .flex_none()
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().colors.text_tertiary)
            .child(label),
    )
}

fn transcript(id: &str) -> PlaceholderLines {
    PlaceholderLines::new(id.to_string(), loading::TRANSCRIPT_BARS)
        .label("Loading the conversation")
        .surface(loading::TRANSCRIPT_BLOCK)
}

impl LoadingSection {
    fn loaders(&self, cx: &App) -> Div {
        row("Loader, 14, 16 and 20", cx).child(
            div()
                .flex()
                .items_center()
                .gap(space::XL)
                .child(Loader::new("gallery.loading.loader.14").size(glyph::MD))
                .child(Loader::new("gallery.loading.loader.16").size(glyph::LG))
                .child(Loader::new("gallery.loading.loader.20")),
        )
    }

    fn skeletons(&self, cx: &App) -> Div {
        row("Transcript, pending chat", cx).child(
            div()
                .flex()
                .gap(space::XXL)
                .child(
                    div()
                        .w(loading::MAX_WIDTH)
                        .child(transcript("gallery.loading.transcript")),
                )
                .child(
                    div().w(loading::MAX_WIDTH).child(
                        PlaceholderLines::new("gallery.loading.pending", loading::PENDING_BARS)
                            .label("Starting chat")
                            .surface(loading::PENDING_BLOCK),
                    ),
                ),
        )
    }

    fn card(&self, cx: &App) -> Div {
        row("Loading surface", cx).child(
            LoadingSurface::new("gallery.loading.card")
                .radius(radius::CARD)
                .w(CARD.width)
                .h(CARD.height),
        )
    }

    fn region(&self, cx: &mut Context<Self>) -> Div {
        let colors = cx.theme().colors;
        let content = div()
            .p(space::LG)
            .text_size(text::BODY.0)
            .line_height(text::BODY.1)
            .text_color(colors.text_secondary)
            .child("The content arrives and the skeleton crossfades to it in 160 ms.");
        row("Region", cx).child(
            div()
                .flex()
                .flex_col()
                // The button keeps its own width above the region.
                .items_start()
                .gap(space::MD)
                .child(
                    Button::new(
                        "gallery.loading.region.toggle",
                        if self.loading { "Finish" } else { "Load" },
                    )
                    .checked(self.loading)
                    .on_click(cx.listener(|section, _: &ClickEvent, _, cx| {
                        section.loading = !section.loading;
                        cx.notify();
                    })),
                )
                .child(
                    div().w(REGION.width).h(REGION.height).child(
                        LoadingRegion::new("gallery.loading.region", "Example", self.loading)
                            .centered()
                            .placeholder(transcript("gallery.loading.region.lines"))
                            .content(content)
                            .size_full(),
                    ),
                ),
        )
    }

    fn slow(&self, cx: &mut Context<Self>) -> Div {
        let colors = cx.theme().colors;
        let entity = cx.entity();
        row("After 20 s", cx).child(
            div()
                .flex()
                .flex_col()
                .gap(space::MD)
                .child(
                    div().w(REGION.width).h(REGION.height).child(
                        LoadingRegion::new("gallery.loading.waiting", "Example", true)
                            .centered()
                            .slow_detail("The agent server may be busy.")
                            .on_retry(move |_, cx| {
                                entity.update(cx, |section, cx| {
                                    section.retries += 1;
                                    cx.notify();
                                });
                            })
                            .preview_slow()
                            .size_full(),
                    ),
                )
                .child(
                    div()
                        .text_size(text::SMALL.0)
                        .text_color(colors.text_tertiary)
                        .child(format!("Try again pressed {} times", self.retries)),
                ),
        )
    }
}

impl Render for LoadingSection {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(space::XL)
            .child(self.loaders(cx))
            .child(self.skeletons(cx))
            .child(self.card(cx))
            .child(self.region(cx))
            .child(self.slow(cx))
            .automation(Node::new("gallery.loading", Role::Region, "Loading"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{Harness, Options};
    use gpui_kit::TestAppContext;
    use std::time::Duration;

    #[gpui_kit::test]
    fn the_section_shows_every_part_after_the_delay(cx: &mut TestAppContext) {
        let mut ui = Harness::mount(cx, Options::new(1280., 1200.), |_, cx| {
            LoadingSection::new(cx)
        });
        let first = ui.frame();
        assert!(first.contains("gallery.loading"));
        assert!(!first.contains("gallery.loading.loader.20"));
        ui.advance(Duration::from_millis(320));
        let tree = ui.frame();
        tree.assert_no_conflicts();
        for id in [
            "gallery.loading.loader.14",
            "gallery.loading.loader.16",
            "gallery.loading.loader.20",
            "gallery.loading.transcript",
            "gallery.loading.pending",
            "gallery.loading.card",
            "gallery.loading.waiting.loader",
            "gallery.loading.waiting.slow",
            "gallery.loading.waiting.retry",
        ] {
            let node = tree.expect(id);
            assert_eq!(
                node.parent
                    .as_deref()
                    .map(|parent| parent.starts_with("gallery.loading")),
                Some(true),
                "{id}"
            );
        }
        assert_eq!(tree.expect("gallery.loading.loader.14").bounds.width, 14.);
        assert!(!tree.expect("gallery.loading.region").states.busy);

        ui.click("gallery.loading.region.toggle");
        assert!(ui.find("gallery.loading.region").states.busy);
        ui.click("gallery.loading.waiting.retry");
        assert_eq!(ui.read(|section, _| section.retries), 1);
    }
}
