//! Dialogs in a window, driven like a person would: the trigger opens one,
//! the keyboard and the pointer answer it, and the frame shows where the
//! card is and what it painted.

use super::{Dialog, DialogAction, Dismissal, measure};
use crate::automation::{Role, Tree};
use crate::motion::{self, Preference, duration};
use crate::testkit::{self, Harness, Options};
use crate::text_field::TextField;
use crate::theme::{ActiveTheme as _, over};
use crate::{Button, Refusal, Scheme};
use gpui_kit::component::input::InputState;
use gpui_kit::{
    AppContext as _, Context, Entity, Hsla, IntoElement, ParentElement as _, Render, Rgba,
    Styled as _, TestAppContext, Window, div, point, px,
};
use std::time::Duration;

const DIALOG: &str = "probe.dialog";
const OPEN: &str = "probe.open";
const OUTSIDE: &str = "probe.outside";
/// The longest part of the dialog's arrival and departure.
const SETTLED: Duration = duration::DIALOG_MOVE;

/// How the probe draws its dialog.
#[derive(Clone)]
struct Config {
    dismissable: bool,
    field: bool,
    leading: bool,
    /// Lines of text in the body; none draws no body.
    lines: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            dismissable: true,
            field: false,
            leading: true,
            lines: 0,
        }
    }
}

/// A trigger and another button on the surface, and the dialog the trigger
/// opens: Archive, Cancel and a destructive Delete.
struct Probe {
    open: bool,
    config: Config,
    name: Entity<InputState>,
    refusal: Refusal,
    closed: Vec<Dismissal>,
    pressed: Vec<&'static str>,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let config = self.config.clone();
        let this = cx.entity().downgrade();
        let action = |key: &'static str, label: &'static str| {
            let this = this.clone();
            DialogAction::new(key, label).on_press(move |_, cx| {
                this.update(cx, |probe, cx| {
                    probe.pressed.push(key);
                    probe.open = false;
                    cx.notify();
                })
                .ok();
            })
        };
        let mut dialog = Dialog::new(DIALOG, "Delete chat")
            .subtitle("The conversation is removed from the agent server.")
            .open(self.open)
            .trigger(OPEN)
            .dismissable(config.dismissable)
            .refusal(self.refusal)
            .secondary(action("cancel", "Cancel"))
            .primary(action("delete", "Delete").destructive())
            .on_close(cx.listener(|probe, reason: &Dismissal, _, cx| {
                probe.closed.push(*reason);
                probe.open = false;
                cx.notify();
            }));
        if config.leading {
            dialog = dialog.leading(action("archive", "Archive"));
        }
        if config.field || config.lines > 0 {
            let name = self.name.clone();
            dialog = dialog.body(move |_, _| {
                let mut column = div().flex().flex_col();
                if config.field {
                    column = column.child(TextField::new("probe.dialog.name", "Name", &name));
                }
                for line in 0..config.lines {
                    column = column.child(format!("Line {line} of the body"));
                }
                column.into_any_element()
            });
        }
        div()
            .size_full()
            .bg(cx.theme().colors.surface)
            .flex()
            .gap(px(12.))
            .p(px(40.))
            .child(
                Button::new(OPEN, "Open").on_click(cx.listener(|probe, _, _, cx| {
                    probe.open = true;
                    cx.notify();
                })),
            )
            .child(Button::new(OUTSIDE, "Outside"))
            .child(dialog)
    }
}

fn mount_with(cx: &TestAppContext, options: Options, config: Config) -> Harness<Probe> {
    Harness::mount(cx, options, |window, cx| {
        let name = cx.new(|cx| InputState::new(window, cx).default_value("Fix the build"));
        cx.new(|_| Probe {
            open: false,
            config,
            name,
            refusal: Refusal::default(),
            closed: Vec::new(),
            pressed: Vec::new(),
        })
    })
}

fn mount(cx: &TestAppContext, config: Config) -> Harness<Probe> {
    mount_with(cx, Options::default(), config)
}

/// Opens the dialog from its trigger and lets it settle.
fn open(ui: &mut Harness<Probe>) -> Tree {
    ui.click(OPEN);
    settle(ui);
    ui.frame()
}

/// Lets an arrival or a departure finish, one frame at a time.
fn settle(ui: &mut Harness<Probe>) {
    ui.frame();
    ui.advance(SETTLED);
    ui.frame();
}

/// The id of the node that has the keyboard.
fn focused(tree: &Tree) -> Option<String> {
    tree.nodes
        .iter()
        .find(|node| node.states.focused && node.id.as_ref() != DIALOG)
        .map(|node| node.id.to_string())
}

/// The card's chrome: the quad painted with the dialog's radius.
fn chrome(ui: &mut Harness<Probe>) -> testkit::Paint {
    ui.paint()
        .into_iter()
        .find(|paint| {
            paint.corner_radii[0] == crate::tokens::radius::DIALOG.as_f32()
                && paint.fill.is_some_and(|fill| fill.a > 0.)
        })
        .expect("the card is painted")
}

/// The card's edge: the renderer draws a rounded border as quads of their
/// own, with a clear fill.
fn edge(ui: &mut Harness<Probe>) -> testkit::Paint {
    ui.paint()
        .into_iter()
        .find(|paint| {
            paint.corner_radii[0] == crate::tokens::radius::DIALOG.as_f32()
                && paint.border_widths[0] > 0.
        })
        .expect("the card's edge is painted")
}

fn opaque(color: Hsla) -> Hsla {
    Hsla { a: 1., ..color }
}

#[gpui_kit::test]
fn a_dialog_opens_centred_with_its_parts_in_the_reference_order(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Config::default());
    assert!(!ui.frame().contains(DIALOG));
    let tree = open(&mut ui);
    tree.assert_no_conflicts();
    assert_eq!(tree.unlabeled().count(), 0);

    let dialog = tree.expect(DIALOG);
    assert_eq!(dialog.role, Role::Dialog);
    assert!(dialog.states.modal, "the window behind it is inert");
    assert_eq!(dialog.label.as_ref(), "Delete chat");
    assert_eq!(
        dialog.description.as_deref(),
        Some("The conversation is removed from the agent server.")
    );
    // 440 wide, in the middle of a 1280 by 800 window.
    let card = dialog.bounds;
    assert_eq!((card.x, card.width), (420., 440.));
    assert!((card.y + card.height / 2. - 400.).abs() < 0.5, "{card:?}");

    // The title 20 px in and 18 px down; the subtitle 4 px under it.
    let title = tree.expect("probe.dialog.title");
    assert_eq!(title.role, Role::Heading);
    assert_eq!(
        (title.bounds.x, title.bounds.y),
        (card.x + 20., card.y + 18.)
    );
    assert_eq!(title.bounds.height, 24.);
    let subtitle = tree.expect("probe.dialog.subtitle");
    assert_eq!(subtitle.bounds.y, title.bounds.y + 24. + 4.);

    // Leading, then a gap, then Cancel and Delete on the trailing edge, 8 px
    // apart, 20 px from the side and 16 from the bottom, each 32 high and at
    // least 80 wide.
    let archive = tree.expect("probe.dialog.action.archive").bounds;
    let cancel = tree.expect("probe.dialog.action.cancel").bounds;
    let delete = tree.expect("probe.dialog.action.delete").bounds;
    assert_eq!(archive.x, card.x + 20.);
    assert_eq!(cancel.x + cancel.width + 8., delete.x);
    assert_eq!(delete.x + delete.width, card.x + card.width - 20.);
    assert!(archive.x + archive.width < cancel.x);
    for button in [archive, cancel, delete] {
        assert_eq!(button.height, 32.);
        assert!(button.width >= 80., "{button:?}");
        assert_eq!(button.y + button.height, card.y + card.height - 16.);
    }

    // The close button sits 15 px in from the corner, and the scrim is there.
    let close = tree.expect("probe.dialog.close");
    assert_eq!(close.role, Role::IconButton);
    assert_eq!(close.label.as_ref(), "Close");
    assert_eq!(
        close.bounds.x + close.bounds.width,
        card.x + card.width - 15.
    );
    assert_eq!(close.bounds.y, card.y + 15.);
    assert!(tree.contains("probe.dialog.scrim"));
}

#[gpui_kit::test]
fn the_scrim_dims_the_window_and_the_card_takes_the_overlay_fill(cx: &mut TestAppContext) {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let mut ui = mount_with(cx, Options::default().scheme(scheme), Config::default());
        let tree = open(&mut ui);
        let colors = ui.read(|_, cx| cx.theme().colors);
        let card = tree.expect(DIALOG).bounds;
        let corner = point(px(10.), px(700.));
        let (painted, expected) = (ui.fill_at(corner), over(colors.scrim, colors.surface));
        assert!(
            testkit::same_color(painted, expected, 0.01),
            "{scheme:?}: {painted:?} against {:?}",
            Rgba::from(expected)
        );
        // Inside the card, over the scrim: the opaque overlay fill.
        let inside = point(px(card.x + 200.), px(card.y + 4.));
        assert!(
            testkit::same_color(ui.fill_at(inside), opaque(colors.overlay), 0.01),
            "{scheme:?}"
        );
        assert_eq!(chrome(&mut ui).bounds.width, 440.);
    }
}

#[gpui_kit::test]
fn opening_gives_the_first_stop_the_keyboard_and_tab_stays_inside(cx: &mut TestAppContext) {
    let mut ui = mount(
        cx,
        Config {
            field: true,
            ..Config::default()
        },
    );
    let tree = open(&mut ui);
    assert_eq!(focused(&tree).as_deref(), Some("probe.dialog.name"));

    // Tab goes round the dialog in the keyboard's order, and only there.
    let order = [
        "probe.dialog.action.archive",
        "probe.dialog.action.cancel",
        "probe.dialog.action.delete",
        "probe.dialog.close",
        "probe.dialog.name",
        "probe.dialog.action.archive",
    ];
    for expected in order {
        ui.press("tab");
        assert_eq!(focused(&ui.frame()).as_deref(), Some(expected));
    }
    ui.press("shift-tab");
    ui.press("shift-tab");
    assert_eq!(focused(&ui.frame()).as_deref(), Some("probe.dialog.close"));
    assert!(!ui.find(OUTSIDE).states.focused);
}

#[gpui_kit::test]
fn without_a_field_the_footer_s_first_action_takes_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = mount(
        cx,
        Config {
            leading: false,
            ..Config::default()
        },
    );
    let tree = open(&mut ui);
    // Cancel comes before Delete: the safe answer is the one Enter presses.
    assert_eq!(
        focused(&tree).as_deref(),
        Some("probe.dialog.action.cancel")
    );
    ui.press("enter");
    assert_eq!(ui.read(|probe, _| probe.pressed.clone()), ["cancel"]);
}

#[gpui_kit::test]
fn escape_the_scrim_and_the_close_button_ask_to_close(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Config::default());
    open(&mut ui);
    ui.press("escape");
    assert_eq!(
        ui.read(|probe, _| probe.closed.clone()),
        [Dismissal::Escape]
    );
    // The dialog node goes at once; the card leaves, then the trigger has
    // the keyboard back.
    assert!(!ui.frame().contains(DIALOG));
    settle(&mut ui);
    let tree = ui.frame();
    assert!(!tree.contains("probe.dialog.scrim"));
    assert!(tree.expect(OPEN).states.focused);

    open(&mut ui);
    ui.click(point(px(12.), px(780.)));
    open(&mut ui);
    ui.click("probe.dialog.close");
    assert_eq!(
        ui.read(|probe, _| probe.closed.clone()),
        [
            Dismissal::Escape,
            Dismissal::Backdrop,
            Dismissal::CloseButton
        ]
    );
    assert!(ui.read(|probe, _| probe.pressed.is_empty()));
}

#[gpui_kit::test]
fn a_press_on_the_scrim_reaches_nothing_beneath_it(cx: &mut TestAppContext) {
    let mut ui = mount(
        cx,
        Config {
            dismissable: false,
            ..Config::default()
        },
    );
    open(&mut ui);
    let outside = ui.find(OUTSIDE).bounds.center();
    ui.click(outside);
    let tree = ui.frame();
    assert!(
        tree.contains(DIALOG),
        "a dialog that must be answered stays"
    );
    assert!(!tree.expect(OUTSIDE).states.focused);
    assert!(ui.read(|probe, _| probe.closed.is_empty()));
}

#[gpui_kit::test]
fn escape_in_a_field_without_a_cancel_handler_reaches_the_dialog(cx: &mut TestAppContext) {
    let mut ui = mount(
        cx,
        Config {
            field: true,
            ..Config::default()
        },
    );
    open(&mut ui);
    ui.type_text(" now");
    ui.press("escape");
    assert_eq!(
        ui.read(|probe, _| probe.closed.clone()),
        [Dismissal::Escape]
    );
}

#[gpui_kit::test]
fn the_actions_run_their_handlers_and_a_leaving_card_takes_no_press(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Config::default());
    open(&mut ui);
    let delete = ui.find("probe.dialog.action.delete").bounds.center();
    ui.click("probe.dialog.action.delete");
    assert_eq!(ui.read(|probe, _| probe.pressed.clone()), ["delete"]);
    // Pressed again while the card fades out: nothing more happens.
    ui.frame();
    ui.click(delete);
    assert_eq!(ui.read(|probe, _| probe.pressed.clone()), ["delete"]);
    settle(&mut ui);
    assert!(ui.find(OPEN).states.focused);
}

#[gpui_kit::test]
fn a_leaving_card_lists_none_of_its_controls(cx: &mut TestAppContext) {
    let mut ui = mount(
        cx,
        Config {
            field: true,
            ..Config::default()
        },
    );
    let tree = open(&mut ui);
    assert!(tree.contains("probe.dialog.action.delete"));
    assert!(tree.contains("probe.dialog.name"));
    ui.click("probe.dialog.action.cancel");
    // Still fading: drawn, but nothing in it can be acted on, so nothing in
    // it is listed (its own node went at once).
    ui.advance(Duration::from_millis(40));
    let leaving = ui.frame();
    let listed: Vec<&str> = leaving
        .nodes
        .iter()
        .map(|node| &*node.id)
        .filter(|id| id.starts_with(DIALOG))
        .collect();
    assert!(listed.is_empty(), "a leaving card lists {listed:?}");
    assert!(leaving.contains(OPEN) && leaving.contains(OUTSIDE));
}

/// The first frames of an arrival: a transparent card is not painted at all,
/// so the course starts a few milliseconds in.
const EARLY: Duration = Duration::from_millis(4);

#[gpui_kit::test]
fn the_card_rises_and_fades_in_then_leaves_the_same_way(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Config::default());
    ui.click(OPEN);
    ui.frame();
    ui.advance(EARLY);
    let first = chrome(&mut ui);
    ui.advance(Duration::from_millis(60));
    let later = chrome(&mut ui);
    let rest_y = {
        settle(&mut ui);
        chrome(&mut ui).bounds.y
    };
    // It comes from up to 6 px lower, nearly transparent, and rises.
    let (start, then) = (first.bounds.y - rest_y, later.bounds.y - rest_y);
    assert!(start > 0. && start <= 6., "{start}");
    assert!(then > 0. && then < start, "{then} after {start}");
    let alpha = |paint: &testkit::Paint| paint.fill.map_or(0., |fill| fill.a);
    assert!(
        alpha(&first) < 0.2 && alpha(&first) < alpha(&later),
        "{first:?}"
    );

    ui.press("escape");
    ui.frame();
    ui.advance(duration::DIALOG_FADE / 2);
    let leaving = chrome(&mut ui);
    assert!(leaving.bounds.y > rest_y && leaving.bounds.y < rest_y + 6.);
    let alpha = leaving.fill.map_or(0., |fill| fill.a);
    assert!(alpha > 0. && alpha < 1., "{alpha}");
    ui.advance(SETTLED);
    assert!(
        !ui.paint()
            .iter()
            .any(|paint| paint.corner_radii[0] == crate::tokens::radius::DIALOG.as_f32())
    );
}

/// The card's horizontal place through a refusal, sampled every 10 ms.
fn shake_course(ui: &mut Harness<Probe>) -> Vec<f32> {
    let mut course = Vec::new();
    for _ in 0..40 {
        course.push(ui.frame().expect(DIALOG).bounds.x);
        ui.advance(Duration::from_millis(10));
    }
    course
}

#[gpui_kit::test]
fn a_dialog_that_must_be_answered_shakes_instead_of_closing(cx: &mut TestAppContext) {
    let mut ui = mount(
        cx,
        Config {
            dismissable: false,
            ..Config::default()
        },
    );
    let rest = open(&mut ui).expect(DIALOG).bounds.x;
    ui.press("escape");
    assert!(ui.read(|probe, _| probe.closed.is_empty()));
    let course = shake_course(&mut ui);
    let (left, right) = course
        .iter()
        .fold((rest, rest), |(low, high), x| (low.min(*x), high.max(*x)));
    assert!(
        (rest - left - 6.).abs() < 0.6 && (right - rest - 6.).abs() < 0.6,
        "{course:?}"
    );
    assert_eq!(*course.last().unwrap(), rest, "back in place after 360 ms");

    // A press on the scrim is refused the same way; the close button is not.
    ui.click(point(px(12.), px(780.)));
    assert!(shake_course(&mut ui).iter().any(|x| *x != rest));
    ui.click("probe.dialog.close");
    assert_eq!(
        ui.read(|probe, _| probe.closed.clone()),
        [Dismissal::CloseButton]
    );
}

#[gpui_kit::test]
fn the_owner_s_refusal_shakes_the_card(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Config::default());
    let rest = open(&mut ui).expect(DIALOG).bounds.x;
    ui.update(|probe, _, cx| {
        probe.refusal.raise();
        cx.notify();
    });
    ui.frame();
    ui.advance(Duration::from_millis(162));
    // 45% of the shake: its deepest swing to the left.
    let x = ui.frame().expect(DIALOG).bounds.x;
    assert!((rest - 6. - x).abs() < 0.6, "{x} from {rest}");
}

#[gpui_kit::test]
fn under_reduced_motion_the_card_fades_in_place_and_a_refusal_flashes_its_edge(
    cx: &mut TestAppContext,
) {
    let mut ui = mount(
        cx,
        Config {
            dismissable: false,
            ..Config::default()
        },
    );
    ui.cx()
        .update(|cx| motion::set_preference(Preference::Reduce, cx));
    ui.click(OPEN);
    ui.frame();
    ui.advance(EARLY);
    let first = chrome(&mut ui);
    ui.advance(duration::DIALOG_FADE / 2);
    let midway = chrome(&mut ui);
    settle(&mut ui);
    let rest = chrome(&mut ui);
    assert_eq!(first.bounds.y, rest.bounds.y, "it does not rise");
    // The fade keeps its timing.
    let alpha = midway.fill.map_or(0., |fill| fill.a);
    assert!(alpha > 0. && alpha < 1., "{alpha}");

    let colors = ui.read(|_, cx| cx.theme().colors);
    ui.press("escape");
    ui.frame();
    let flashing = edge(&mut ui);
    assert_eq!(flashing.bounds.x, rest.bounds.x, "it does not move");
    assert!(
        testkit::same_color(flashing.border_color, colors.danger, 0.02),
        "{:?}",
        flashing.border_color
    );
    ui.advance(duration::SHAKE / 2);
    let fading = edge(&mut ui).border_color;
    assert!(!testkit::same_color(fading, colors.danger, 0.02));
    ui.advance(duration::SHAKE / 2);
    let after = edge(&mut ui);
    assert!(testkit::same_color(
        after.border_color,
        colors.hairline(),
        0.01
    ));
}

#[gpui_kit::test]
fn a_long_body_scrolls_between_a_fixed_header_and_footer(cx: &mut TestAppContext) {
    let mut ui = mount_with(
        cx,
        Options::new(1280., 480.),
        Config {
            lines: 60,
            ..Config::default()
        },
    );
    let tree = open(&mut ui);
    let card = tree.expect(DIALOG).bounds;
    // As tall as the window allows: 24 px kept above and below.
    assert_eq!((card.y, card.height), (24., 480. - 48.));
    let body = tree.expect("probe.dialog.body").bounds;
    let delete = tree.expect("probe.dialog.action.delete").bounds;
    assert!(body.y + body.height <= delete.y);
    let fades = |ui: &mut Harness<Probe>| {
        ui.paint_within("probe.dialog.body")
            .into_iter()
            .filter(|paint| paint.fill.is_none() && paint.bounds.width == body.width)
            .map(|paint| paint.bounds)
            .collect::<Vec<_>>()
    };
    // At the top, only the bottom edge fades, over the reference's 20 px.
    let at_top = fades(&mut ui);
    assert_eq!(at_top.len(), 1, "{at_top:?}");
    assert_eq!(at_top[0].height, measure::FADE.as_f32());
    assert_eq!(at_top[0].y + at_top[0].height, body.y + body.height);

    ui.scroll("probe.dialog.body", point(px(0.), px(-200.)));
    let both = fades(&mut ui);
    assert_eq!(both.len(), 2, "{both:?}");
    let tree = ui.frame();
    assert_eq!(tree.expect("probe.dialog.title").bounds.y, card.y + 18.);
    assert_eq!(tree.expect("probe.dialog.action.delete").bounds, delete);
}
