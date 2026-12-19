//! A region whose content loads: a placeholder while it is on its way, a
//! crossfade to the content when it arrives, and a notice with Try again
//! when the wait grows long (PRM-55, PRM-56, MOT-42).
//!
//! # Anatomy
//!
//! A column, sized by the caller, holding the content once it has loaded.
//! While it loads, a layer holds the placeholder (a [`Loader`] unless the
//! caller gives a skeleton), centred when asked, and later the slow notice
//! under it: a line of 14/21 tertiary text, centred, at most four lines, and
//! a Try again button when the caller can retry.
//!
//! # States
//!
//! - Loading: the placeholder shows after its own 200 ms delay, so a quick
//!   load paints its content straight away. The region is busy from the first
//!   frame, so a script waits for loading to finish without racing the delay.
//! - Slow: after 20 s still loading (MOT-42), the notice fades in: "This is
//!   taking longer than usual.", then the caller's detail, such as "The agent
//!   server may be busy.". Try again hides it, runs the caller's retry and
//!   starts the 20 s again.
//! - Loaded: the content. When the placeholder had shown, the two crossfade
//!   over 160 ms on one clock, the placeholder fading out over the content as
//!   the content fades in; the reference swaps at once. A placeholder that
//!   never showed gives way at once. Content passed while loading is not
//!   drawn.
//!
//! Fades keep their timing under reduced motion, like every fade.
//!
//! # Automation
//!
//! - `<id>`: region, the caller's label, busy while loading.
//! - `<id>.loader`: the default placeholder (see [`Loader`]).
//! - `<id>.slow`: notice, labelled with its text.
//! - `<id>.retry`: button, "Try again".

use crate::Button;
use crate::automation::{Automation as _, Node, Role};
use crate::interaction::child_id;
use crate::loader::Loader;
use crate::motion::{Appearance, Timing, curve, delay, duration, presence};
use crate::theme::ActiveTheme as _;
use crate::tokens::{space, text};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ElementId, IntoElement, ParentElement as _, Refineable as _, RenderOnce,
    SharedString, StyleRefinement, Styled, Window, div, point, px,
};
use std::rc::Rc;

/// The first sentence of the slow notice (MOT-42).
pub const SLOW_NOTICE: &str = "This is taking longer than usual.";

/// The longest the slow notice runs before it is cut (PAN-60).
const NOTICE_LINES: usize = 4;

type RetryHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A region that loads. See the module documentation.
#[derive(IntoElement)]
pub struct LoadingRegion {
    id: SharedString,
    label: SharedString,
    loading: bool,
    placeholder: Option<AnyElement>,
    content: Option<AnyElement>,
    centered: bool,
    detail: Option<SharedString>,
    on_retry: Option<RetryHandler>,
    preview_slow: bool,
    style: StyleRefinement,
}

impl LoadingRegion {
    /// `id` is the automation id, a dotted path derived from data, and
    /// `label` names what the region holds, such as "Conversation".
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, loading: bool) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            loading,
            placeholder: None,
            content: None,
            centered: false,
            detail: None,
            on_retry: None,
            preview_slow: false,
            style: StyleRefinement::default(),
        }
    }

    /// What stands in for the content while it loads, such as
    /// [`crate::PlaceholderLines`]. Pass it on every frame, also once loaded:
    /// it keeps being drawn while it fades out.
    pub fn placeholder(mut self, placeholder: impl IntoElement) -> Self {
        self.placeholder = Some(placeholder.into_any_element());
        self
    }

    /// The content, once it has loaded.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// Centres the placeholder and the notice in the region, as a chat that
    /// opens does.
    pub fn centered(mut self) -> Self {
        self.centered = true;
        self
    }

    /// The sentence after "This is taking longer than usual.", saying what
    /// may be slow.
    pub fn slow_detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Offers Try again on the slow notice, which runs `retry`.
    pub fn on_retry(mut self, retry: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(retry));
        self
    }

    /// Shows the slow notice at once while loading, for the component
    /// gallery.
    pub fn preview_slow(mut self) -> Self {
        self.preview_slow = true;
        self
    }
}

impl Styled for LoadingRegion {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The placeholder giving way: nothing on the way in, where its own delay
/// and fade rule, and the crossfade on the way out.
fn crossfade() -> Appearance {
    let out = Timing::new(duration::CROSSFADE, curve::EASE_OUT);
    Appearance {
        fade_in: Timing::instant(),
        fade_out: out.clone(),
        move_in: Timing::instant(),
        move_out: out,
        offset: point(px(0.), px(0.)),
    }
}

/// The whole text of the slow notice.
pub fn slow_notice(detail: Option<&str>) -> String {
    match detail {
        Some(detail) => format!("{SLOW_NOTICE} {detail}"),
        None => SLOW_NOTICE.to_string(),
    }
}

impl RenderOnce for LoadingRegion {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::Name(self.id.clone());
        let colors = cx.theme().colors;

        // In step with the placeholder's own delay: whether it has shown in
        // this load, and how far it has faded out since.
        let shown = delay::appear_after(
            child_id(&id, "placeholder"),
            self.loading,
            delay::LOADER,
            window,
            cx,
        );
        let giving_way = presence(
            child_id(&id, "placeholder"),
            shown,
            &crossfade(),
            window,
            cx,
        );
        let leaving = !self.loading && giving_way.is_drawn();

        // Each Try again starts a new wait for the notice.
        let attempt = window.use_keyed_state(child_id(&id, "attempt"), cx, |_, _| 0usize);
        let attempts = *attempt.read(cx);
        let slow = delay::appear_after(
            child_id(&id, format!("slow-{attempts}")),
            self.loading,
            delay::SLOW_NOTICE,
            window,
            cx,
        ) || (self.preview_slow && self.loading);
        let noticed = presence(
            child_id(&id, "slow"),
            slow,
            &Appearance::loader(),
            window,
            cx,
        );

        let content = self.content.filter(|_| !self.loading).map(|content| {
            let opacity = if leaving { 1. - giving_way.opacity } else { 1. };
            div()
                .flex()
                .flex_col()
                .size_full()
                .opacity(opacity)
                .child(content)
        });

        let layer = (self.loading || leaving).then(|| {
            let stand_in = self
                .placeholder
                .unwrap_or_else(|| Loader::new(format!("{}.loader", self.id)).into_any_element());
            let notice = (self.loading && noticed.is_drawn()).then(|| {
                let words: SharedString = slow_notice(self.detail.as_deref()).into();
                let retry = self.on_retry.map(|retry| {
                    Button::new(format!("{}.retry", self.id), "Try again").on_click(
                        move |_, window, cx| {
                            attempt.update(cx, |attempts, cx| {
                                *attempts += 1;
                                cx.notify();
                            });
                            retry(window, cx);
                        },
                    )
                });
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(space::MD)
                    .opacity(noticed.opacity)
                    .child(
                        div()
                            .text_size(text::LEAD.0)
                            .line_height(text::LEAD.1)
                            .text_color(colors.text_tertiary)
                            .text_center()
                            .line_clamp(NOTICE_LINES)
                            .child(words.clone()),
                    )
                    .children(retry)
                    .automation(Node::new(format!("{}.slow", self.id), Role::Notice, words))
            });
            let opacity = if self.loading { 1. } else { giving_way.opacity };
            div()
                .flex()
                .flex_col()
                .w_full()
                .gap(space::XL)
                .when(self.centered, |layer| layer.items_center().justify_center())
                .map(|layer| {
                    if self.loading {
                        layer.flex_grow(1.)
                    } else {
                        // Over the content while it fades out.
                        layer.absolute().inset_0()
                    }
                })
                .opacity(opacity)
                .child(stand_in)
                .children(notice)
        });

        let mut root = div().relative().flex().flex_col();
        root.style().refine(&self.style);
        root.children(content)
            .children(layer)
            .automation(Node::new(self.id, Role::Region, self.label).busy(self.loading))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slow_notice_reads_as_one_message() {
        assert_eq!(slow_notice(None), "This is taking longer than usual.");
        assert_eq!(
            slow_notice(Some("The agent server may be busy.")),
            "This is taking longer than usual. The agent server may be busy."
        );
    }

    #[test]
    fn the_placeholder_leaves_over_the_crossfade_and_arrives_at_once() {
        let appearance = crossfade();
        assert_eq!(appearance.fade_in.duration, std::time::Duration::ZERO);
        assert_eq!(appearance.fade_out.duration, duration::CROSSFADE);
        assert_eq!(duration::CROSSFADE.as_millis(), 160);
    }
}
