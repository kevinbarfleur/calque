//! One toast card: its tone, its parts, and how it arrives and leaves.

use super::{Toast, ToastKind};
use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::icon::{Glyph, IconButton, IconButtonVariant, IconName, Symbol};
use crate::interaction::{TrackInteraction as _, tracker};
use crate::motion::{self, Appearance, Progress};
use crate::theme::{ActiveTheme as _, Colors, Elevate as _, Elevation, Status, mix};
use crate::tokens::{self, ControlSize, radius, row, row_group, space, text, toast as measure};
use gpui_kit::base::Button as Control;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, Hsla, IntoElement, ParentElement as _,
    Pixels, Point, SharedString, Styled as _, Window, div, point,
};
use std::rc::Rc;
use std::time::Instant;

/// What a kind of toast looks like (PRM-50): its status icon, the colour of
/// the icon and of the action, and the tinted disc behind the icon for the
/// typed kinds.
///
/// The reference lays its tint over the whole card. Our hues are brighter
/// than its tint step, and over the whole card they take the description
/// and the caption under 4.5:1 in the dark scheme; the tint sits behind the
/// icon instead, as the theme's tint role and 12-gaps 4 ("an 18 px status
/// icon over a status tint") describe it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub icon: Option<IconName>,
    pub ink: Hsla,
    pub disc: Option<Hsla>,
}

impl Tone {
    pub fn of(kind: ToastKind, colors: &Colors) -> Self {
        let neutral = Self {
            icon: None,
            ink: colors.text_secondary,
            disc: None,
        };
        let hued = |icon: IconName, status: Status| {
            let hue = colors.hue(status);
            Self {
                icon: Some(icon),
                ink: hue.strong,
                disc: Some(hue.tint),
            }
        };
        match kind {
            ToastKind::Plain => neutral,
            ToastKind::Info => Self {
                icon: Some(IconName::Info),
                ..neutral
            },
            ToastKind::Success => hued(IconName::CircleCheckBig, Status::Success),
            ToastKind::Warning => hued(IconName::TriangleAlert, Status::Waiting),
            ToastKind::Error => hued(IconName::CircleX, Status::Danger),
        }
    }
}

/// What to draw a card with on one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardFrame {
    pub opacity: f32,
    pub offset: Point<Pixels>,
    /// Whether it is drawn at all.
    pub drawn: bool,
    /// Whether the next frame differs.
    pub moving: bool,
}

/// How a card arrives and leaves: in from the side as it fades in, out with
/// a fade in place (12-gaps 4: "enter from 12 px to the right with a 200 ms
/// ease-out fade, exit with a 160 ms fade"). The presence of
/// [`crate::motion::presence`] would slide it back as it fades; a card
/// leaves where the person last saw it. Under reduced motion it fades in
/// place both ways. Clock-free.
#[derive(Clone, Debug)]
pub struct CardMotion {
    fade: Progress,
    travel: Progress,
}

impl CardMotion {
    /// Not yet seen: the first time it shows, it enters.
    pub fn absent(now: Instant) -> Self {
        Self {
            fade: Progress::at(0., now),
            travel: Progress::at(0., now),
        }
    }

    pub fn update(
        &mut self,
        shown: bool,
        appearance: &Appearance,
        reduced: bool,
        now: Instant,
    ) -> CardFrame {
        if shown {
            self.fade.head_for(1., &appearance.fade_in, now);
            self.travel.head_for(1., &appearance.move_in, now);
        } else {
            self.fade.head_for(0., &appearance.fade_out, now);
            // A card dismissed mid-entrance stops where it is.
            let here = self.travel.value(now);
            self.travel.jump(here, now);
        }
        if reduced {
            self.travel.jump(1., now);
        }
        let opacity = self.fade.value(now).clamp(0., 1.);
        let moving = self.fade.is_moving(now) || self.travel.is_moving(now);
        let drawn = shown || moving;
        if !drawn {
            // Gone: the next entrance starts from the side again.
            self.travel.jump(0., now);
        }
        let remaining = 1. - self.travel.value(now);
        CardFrame {
            opacity,
            offset: point(
                appearance.offset.x * remaining,
                appearance.offset.y * remaining,
            ),
            drawn,
            moving,
        }
    }
}

pub(crate) type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What the controls of a live card do. A leaving card has none.
pub(crate) struct Controls {
    pub close: Click,
    pub action: Option<Click>,
    pub body: Option<Click>,
}

/// The automation id of a toast's card, and the prefix of its parts.
pub fn node_id(key: &str) -> SharedString {
    format!("{}.{key}", super::NODE).into()
}

/// The card of `toast`, filling the stack's width. `controls` is `None`
/// while the card leaves: it then takes no input and declares no node.
pub(crate) fn card(
    key: &str,
    toast: &Toast,
    controls: Option<Controls>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let colors = cx.theme().colors;
    let tone = Tone::of(toast.kind, &colors);
    let id = node_id(key);
    let (close, action, body) = match controls {
        Some(controls) => (Some(controls.close), controls.action, controls.body),
        None => (None, None, None),
    };

    let lead = div()
        .flex()
        .items_center()
        .gap(measure::GAP)
        .min_w_0()
        .children(tone.icon.map(|icon| {
            div()
                .flex_none()
                .size(measure::DISC)
                .flex()
                .items_center()
                .justify_center()
                .rounded(radius::PILL)
                .when_some(tone.disc, |disc, tint| disc.bg(tint))
                .child(Glyph::STATUS.icon(icon, tone.ink))
        }))
        .child(texts(toast, &colors));
    let lead = match body.filter(|_| toast.on_press.is_some()) {
        Some(press) => pressable(
            format!("{id}.body").into(),
            &toast.title,
            lead,
            press,
            window,
            cx,
        ),
        None => lead.into_any_element(),
    };
    let indent = if tone.icon.is_some() {
        measure::DISC + measure::GAP
    } else {
        Pixels::ZERO
    };
    let action_part = toast.action.as_ref().map(|spec| {
        let part = match &action {
            Some(press) => action_text(
                format!("{id}.action").into(),
                spec.label.clone(),
                tone.ink,
                press.clone(),
                window,
                cx,
            ),
            None => action_label(spec.label.clone(), tone.ink).into_any_element(),
        };
        div().pl(indent).flex().child(part)
    });
    let close_part = match close {
        Some(press) => IconButton::new(format!("{id}.close"), Symbol::Close, "Close notification")
            .variant(IconButtonVariant::Round)
            .size(ControlSize::Medium)
            .glyph(Glyph::ROW)
            .on_click(move |event, window, cx| press(event, window, cx))
            .into_any_element(),
        // The close button at rest, for a card that leaves.
        None => div()
            .flex_none()
            .size(ControlSize::Medium.height())
            .flex()
            .items_center()
            .justify_center()
            .child(Glyph::ROW.face(Symbol::Close, colors.text_secondary))
            .into_any_element(),
    };

    div()
        .w_full()
        .rounded(radius::OVERLAY)
        .elevated(Elevation::Floating, &colors)
        .child(
            div()
                .flex()
                .items_center()
                .gap(measure::GAP)
                .pt(measure::PADDING_Y)
                .pb(measure::PADDING_Y)
                .pl(measure::PADDING_START)
                .pr(measure::PADDING_END)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(lead)
                        .children(action_part),
                )
                .child(close_part),
        )
        .into_any_element()
}

/// The title, the description and the caption (PRM-50).
fn texts(toast: &Toast, colors: &Colors) -> Div {
    let line = |words: SharedString, color: Hsla| {
        div()
            .text_size(text::BODY.0)
            .line_height(row::TITLE_LINE)
            .text_color(color)
            .child(words)
    };
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(space::ROW_GAP)
        .child(line(toast.title.clone(), colors.text).font_weight(FontWeight::SEMIBOLD))
        .children(
            toast
                .description
                .clone()
                .map(|description| line(description, colors.text_secondary)),
        )
        .children(toast.caption.clone().map(|caption| {
            div()
                .text_size(text::LABEL.0)
                .line_height(text::LABEL.1)
                .text_color(colors.text_tertiary)
                .truncate()
                .child(caption)
        }))
}

/// The action's label at rest: 13 on 20, weight 700, 4 above and 4 around
/// it vertically (PRM-50).
fn action_label(label: SharedString, color: Hsla) -> Div {
    div()
        .mt(space::XS)
        .py(space::XS)
        .text_size(text::BODY.0)
        .line_height(row_group::CAPTION_LINE)
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .child(label)
}

/// The action: a text button in the tone's colour. Under the pointer it
/// moves a status step toward the text colour, timed as every hover; while
/// pressed it dims at once (MOT-33: an instant opacity swap).
fn action_text(
    id: SharedString,
    label: SharedString,
    ink: Hsla,
    press: Click,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let colors = cx.theme().colors;
    let element = ElementId::Name(id.clone());
    let state = tracker(&element, window, cx);
    let interaction = *state.read(cx);
    let lit = transition(
        (element.clone(), "ink"),
        if interaction.hovered { 1. } else { 0. },
        if interaction.hovered {
            motion::hover_in()
        } else {
            motion::hover_out()
        },
        window,
        cx,
    );
    let color = mix(ink, colors.text, lit * colors.status_strong);
    let focus_handle = focus::handle(&element, window, cx);
    let ring_visible = focus::is_visible(&focus_handle, window);
    let ring = focus::ring(&element, ring_visible, radius::CONTROL, window, cx);
    let node = Node::new(id, Role::Button, label.clone())
        .hovered(interaction.hovered)
        .pressed(interaction.is_pressed())
        .focus(&focus_handle, window);
    Control::new(element)
        .relative()
        .flex_none()
        .mt(space::XS)
        .py(space::XS)
        .text_size(text::BODY.0)
        .line_height(row_group::CAPTION_LINE)
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .when(interaction.is_pressed(), |control| {
            control.opacity(tokens::DIMMED_OPACITY)
        })
        .track_focus(&focus_handle)
        .cursor_pointer()
        .track_interaction(&state)
        .on_click(move |event, window, cx| press(event, window, cx))
        .child(label)
        .child(ring)
        .automation(node)
        .into_any_element()
}

/// The icon and the text as one button, for a toast that opens something
/// when pressed (PRM-50: the body dims while pressed and closes the toast).
fn pressable(
    id: SharedString,
    title: &SharedString,
    lead: Div,
    press: Click,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let element = ElementId::Name(id.clone());
    let state = tracker(&element, window, cx);
    let interaction = *state.read(cx);
    let focus_handle = focus::handle(&element, window, cx);
    let ring_visible = focus::is_visible(&focus_handle, window);
    let ring = focus::ring(&element, ring_visible, radius::CONTROL, window, cx);
    let node = Node::new(id, Role::Button, title.clone())
        .hovered(interaction.hovered)
        .pressed(interaction.is_pressed())
        .focus(&focus_handle, window);
    Control::new(element)
        .relative()
        .min_w_0()
        .when(interaction.is_pressed(), |control| {
            control.opacity(tokens::DIMMED_OPACITY)
        })
        .track_focus(&focus_handle)
        .cursor_pointer()
        .track_interaction(&state)
        .on_click(move |event, window, cx| press(event, window, cx))
        .child(lead)
        .child(ring)
        .automation(node)
        .into_any_element()
}

/// The ids of a live card's controls, to find whether the keyboard is in it.
pub(crate) fn control_ids(key: &str, toast: &Toast) -> Vec<SharedString> {
    let id = node_id(key);
    let mut ids = vec![format!("{id}.close").into()];
    if toast.action.is_some() {
        ids.push(format!("{id}.action").into());
    }
    if toast.on_press.is_some() {
        ids.push(format!("{id}.body").into());
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::over;
    use gpui_kit::{Rgba, px};
    use std::time::Duration;

    fn ms(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    fn luminance(color: Hsla) -> f32 {
        let rgba = Rgba::from(color);
        let channel = |value: f32| {
            if value <= 0.03928 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(rgba.r) + 0.7152 * channel(rgba.g) + 0.0722 * channel(rgba.b)
    }

    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_kind_takes_its_icon_and_hue() {
        for colors in [Colors::dark(), Colors::light()] {
            let plain = Tone::of(ToastKind::Plain, &colors);
            assert_eq!((plain.icon, plain.disc), (None, None));
            assert_eq!(plain.ink, colors.text_secondary);
            let info = Tone::of(ToastKind::Info, &colors);
            assert_eq!(info.icon, Some(IconName::Info));
            assert_eq!(info.disc, None, "info has no tint");
            for (kind, icon, status) in [
                (
                    ToastKind::Success,
                    IconName::CircleCheckBig,
                    Status::Success,
                ),
                (ToastKind::Warning, IconName::TriangleAlert, Status::Waiting),
                (ToastKind::Error, IconName::CircleX, Status::Danger),
            ] {
                let tone = Tone::of(kind, &colors);
                let hue = colors.hue(status);
                assert_eq!(tone.icon, Some(icon));
                assert_eq!(tone.ink, hue.strong);
                assert_eq!(tone.disc, Some(hue.tint));
            }
        }
    }

    #[test]
    fn every_line_of_every_kind_reads_on_its_card() {
        for colors in [Colors::dark(), Colors::light()] {
            let card = colors.elevated_fill(Elevation::Floating);
            for kind in ToastKind::ALL {
                let tone = Tone::of(kind, &colors);
                for (role, color, least) in [
                    ("title", colors.text, 7.),
                    ("description", colors.text_secondary, 4.5),
                    ("caption", colors.text_tertiary, 4.5),
                    ("action", tone.ink, 4.5),
                ] {
                    let ratio = contrast(color, card);
                    assert!(ratio >= least, "{kind:?} {role}: {ratio:.2}:1");
                }
                // The icon on its disc.
                let disc = tone.disc.map_or(card, |tint| over(tint, card));
                let ratio = contrast(tone.ink, disc);
                assert!(ratio >= 3., "{kind:?} icon: {ratio:.2}:1");
            }
        }
    }

    #[test]
    fn the_card_takes_the_reference_measures() {
        assert_eq!(measure::PADDING_Y, px(10.));
        assert_eq!(measure::PADDING_START, px(13.));
        assert_eq!(measure::PADDING_END, px(4.));
        assert_eq!(measure::GAP, px(12.));
        assert_eq!(Glyph::STATUS.size, px(18.));
        assert_eq!(measure::DISC, px(28.));
        assert_eq!(ControlSize::Medium.height(), px(28.), "the close button");
        assert_eq!(Glyph::ROW.size, px(14.), "the close cross");
        assert_eq!(radius::OVERLAY, px(12.));
        assert_eq!((text::BODY.0, row::TITLE_LINE), (px(13.), px(17.)));
        assert_eq!(text::LABEL, (px(12.), px(18.)));
        assert_eq!(row_group::CAPTION_LINE, px(20.), "the action's line");
    }

    #[test]
    fn a_card_enters_from_the_side_and_leaves_with_a_fade_in_place() {
        let t0 = Instant::now();
        let appearance = Appearance::toast();
        let mut motion = CardMotion::absent(t0);
        let first = motion.update(true, &appearance, false, t0);
        assert_eq!((first.opacity, first.offset), (0., point(px(12.), px(0.))));
        assert!(first.drawn && first.moving);
        let midway = motion.update(true, &appearance, false, t0 + ms(100));
        assert!(midway.opacity > 0. && midway.opacity < 1.);
        assert!(midway.offset.x > px(0.) && midway.offset.x < px(12.));
        let settled = motion.update(true, &appearance, false, t0 + ms(200));
        assert_eq!((settled.opacity, settled.offset.x), (1., px(0.)));
        assert!(!settled.moving);
        // It leaves where it stands, fading over 160 ms.
        let leaving = motion.update(false, &appearance, false, t0 + ms(1000));
        assert_eq!((leaving.opacity, leaving.offset.x), (1., px(0.)));
        let fading = motion.update(false, &appearance, false, t0 + ms(1080));
        assert!(fading.opacity > 0. && fading.opacity < 1.);
        assert_eq!(fading.offset.x, px(0.));
        let gone = motion.update(false, &appearance, false, t0 + ms(1160));
        assert_eq!(gone.opacity, 0.);
        assert!(!gone.drawn);
        // Shown again, it enters from the side again.
        let again = motion.update(true, &appearance, false, t0 + ms(2000));
        assert_eq!(again.offset.x, px(12.));
    }

    #[test]
    fn a_card_dismissed_mid_entrance_stops_where_it_is() {
        let t0 = Instant::now();
        let appearance = Appearance::toast();
        let mut motion = CardMotion::absent(t0);
        motion.update(true, &appearance, false, t0);
        let entering = motion.update(true, &appearance, false, t0 + ms(50));
        let leaving = motion.update(false, &appearance, false, t0 + ms(50));
        assert_eq!(leaving.offset, entering.offset);
        let later = motion.update(false, &appearance, false, t0 + ms(80));
        assert_eq!(later.offset, entering.offset);
        assert!(later.opacity < leaving.opacity);
    }

    #[test]
    fn under_reduced_motion_a_card_fades_in_place_both_ways() {
        let t0 = Instant::now();
        let appearance = Appearance::toast();
        let mut motion = CardMotion::absent(t0);
        let first = motion.update(true, &appearance, true, t0);
        assert_eq!((first.opacity, first.offset.x), (0., px(0.)));
        let midway = motion.update(true, &appearance, true, t0 + ms(100));
        assert!(
            midway.opacity > 0. && midway.opacity < 1.,
            "the fade keeps its timing"
        );
        assert_eq!(midway.offset.x, px(0.));
        motion.update(true, &appearance, true, t0 + ms(200));
        let leaving = motion.update(false, &appearance, true, t0 + ms(300));
        assert_eq!(leaving.offset.x, px(0.));
        assert!(motion.update(false, &appearance, true, t0 + ms(380)).drawn);
        assert!(!motion.update(false, &appearance, true, t0 + ms(460)).drawn);
    }

    #[test]
    fn a_card_that_never_showed_is_not_drawn() {
        let t0 = Instant::now();
        let mut motion = CardMotion::absent(t0);
        let frame = motion.update(false, &Appearance::toast(), false, t0);
        assert!(!frame.drawn && !frame.moving);
    }
}
