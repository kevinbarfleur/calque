//! Gallery section: motion, live.
//!
//! Each row plays one motion role on demand: the glide spring, an overlay's
//! presence, a loader that waits out its delay, and the measured reveal. The
//! switch at the top overrides the system's reduced-motion setting, so both
//! behaviours can be compared side by side: under reduced motion the knob and
//! the body jump, while the fades keep their timing. Every part is an
//! automation node `gallery.motion.<part>`.

use crate::automation::{Automation as _, Node, Role};
use crate::motion::{self, Appearance, Preference, delay, presence};
use crate::theme::ActiveTheme as _;
use crate::tokens::{ControlSize, radius, space, text};
use crate::{Button, Toggle};
use gpui_kit::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, FontWeight,
    IntoElement as _, ParentElement as _, Pixels, Render, Styled as _, Window, div, px,
};

/// How far the demonstration knob travels. A gallery measure, not a token.
const TRAVEL: Pixels = px(240.);

#[derive(Default)]
pub struct MotionSection {
    right: bool,
    open: bool,
    loading: bool,
    expanded: bool,
}

impl MotionSection {
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self::default())
    }
}

fn row(label: &'static str, cx: &App) -> Div {
    div().flex().items_center().gap(space::LG).child(
        div()
            .w(TRAVEL / 2.)
            .text_size(text::SMALL.0)
            .font_weight(FontWeight::MEDIUM)
            .text_color(cx.theme().colors.text_tertiary)
            .child(label),
    )
}

impl MotionSection {
    fn reduced_switch(&self, cx: &mut Context<Self>) -> Div {
        let reduced = motion::reduced(cx);
        row("Reduced motion", cx).child(
            Toggle::new("gallery.motion.reduce", "Reduced motion", reduced).on_change(
                |reduce, _, cx| {
                    let preference = if reduce {
                        Preference::Reduce
                    } else {
                        Preference::System
                    };
                    motion::set_preference(preference, cx);
                },
            ),
        )
    }

    fn glide_row(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let colors = cx.theme().colors;
        let knob = ControlSize::Medium.height();
        let target = if self.right { TRAVEL - knob } else { px(0.) };
        let left = motion::spring("gallery.motion.glide", target, motion::glide(), window, cx);
        row("Glide", cx)
            .child(
                Button::new("gallery.motion.glide.toggle", "Move").on_click(cx.listener(
                    |section, _: &ClickEvent, _, cx| {
                        section.right = !section.right;
                        cx.notify();
                    },
                )),
            )
            .child(
                div()
                    .relative()
                    .w(TRAVEL)
                    .h(knob)
                    .rounded(radius::TRACK)
                    .bg(colors.wash(colors.state.plate))
                    .child(
                        div()
                            .absolute()
                            .top(px(0.))
                            .left(left)
                            .size(knob)
                            .rounded(radius::TRACK)
                            .bg(colors.indicator)
                            .automation(Node::new(
                                "gallery.motion.glide.knob",
                                Role::Region,
                                "Knob",
                            )),
                    ),
            )
    }

    fn presence_row(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let colors = cx.theme().colors;
        let frame = presence(
            "gallery.motion.presence",
            self.open,
            &Appearance::menu(),
            window,
            cx,
        );
        let card = frame.is_drawn().then(|| {
            div()
                .relative()
                .top(frame.offset.y)
                .left(frame.offset.x)
                .opacity(frame.opacity)
                .px(space::LG)
                .py(space::MD)
                .rounded(radius::OVERLAY)
                .bg(colors.overlay)
                .text_size(text::BODY.0)
                .text_color(colors.text)
                .child("A menu fades in, 4 px from its anchor")
                .automation(Node::new(
                    "gallery.motion.presence.card",
                    Role::Card,
                    "Menu card",
                ))
        });
        row("Presence", cx)
            .child(
                Button::new("gallery.motion.presence.toggle", "Open")
                    .expanded(self.open)
                    .on_click(cx.listener(|section, _: &ClickEvent, _, cx| {
                        section.open = !section.open;
                        cx.notify();
                    })),
            )
            .children(card)
    }

    fn loader_row(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let colors = cx.theme().colors;
        let shows = delay::appear_after(
            "gallery.motion.loader",
            self.loading,
            delay::LOADER,
            window,
            cx,
        );
        let frame = presence(
            "gallery.motion.loader",
            shows,
            &Appearance::loader(),
            window,
            cx,
        );
        let label = frame.is_drawn().then(|| {
            div()
                .opacity(frame.opacity)
                .text_size(text::BODY.0)
                .text_color(colors.text_secondary)
                .child("Loading, shown after 200 ms")
                .automation(Node::new("gallery.motion.loader", Role::Status, "Loading"))
        });
        row("Delayed loader", cx)
            .child(
                Button::new("gallery.motion.loader.toggle", "Load")
                    .checked(self.loading)
                    .on_click(cx.listener(|section, _: &ClickEvent, _, cx| {
                        section.loading = !section.loading;
                        cx.notify();
                    })),
            )
            .children(label)
    }

    fn reveal_row(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let colors = cx.theme().colors;
        let body = motion::reveal(
            "gallery.motion.reveal",
            self.expanded,
            window,
            cx,
            |_, _| -> AnyElement {
                div()
                    .flex()
                    .flex_col()
                    .gap(space::XS)
                    .py(space::MD)
                    .text_size(text::BODY.0)
                    .text_color(colors.text_secondary)
                    .child("The body opens to its measured height")
                    .child("on the reference spring, and can be")
                    .child("sent back halfway.")
                    .into_any_element()
            },
        );
        div()
            .flex()
            .flex_col()
            .child(
                row("Reveal", cx).child(
                    Button::new("gallery.motion.reveal.toggle", "Expand")
                        .expanded(self.expanded)
                        .on_click(cx.listener(|section, _: &ClickEvent, _, cx| {
                            section.expanded = !section.expanded;
                            cx.notify();
                        })),
                ),
            )
            .children(body.map(|body| {
                div().w(TRAVEL * 2.).child(body).automation(Node::new(
                    "gallery.motion.reveal.body",
                    Role::Region,
                    "Body",
                ))
            }))
    }
}

impl Render for MotionSection {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(space::XL)
            .child(self.reduced_switch(cx))
            .child(self.glide_row(window, cx))
            .child(self.presence_row(window, cx))
            .child(self.loader_row(window, cx))
            .child(self.reveal_row(window, cx))
            .automation(Node::new("gallery.motion", Role::Region, "Motion"))
    }
}
