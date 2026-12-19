//! The overlay host in a window: a popover's keys and dismissal, a menu
//! opened inside a popover drawn above it, and one popover shared by two
//! chips gliding from one to the other.

use super::{Anchor, Dismiss, Placement, Side};
use crate::Button;
use crate::automation::Role;
use crate::menu::{Action, Menu};
use crate::motion::{self, Preference, duration};
use crate::popover::Popover;
use crate::testkit::{self, Harness, Options};
use crate::theme::ActiveTheme as _;
use crate::tokens::space;
use gpui_kit::{
    AppContext as _, Context, Hsla, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div, point, px,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const SETTLED: Duration = duration::MENU;
const GLIDE: Duration = duration::CHIP_GLIDE;

/// Two chips at the foot of the window sharing one popover. The first
/// chip's popover holds a button that opens a menu.
struct Chips {
    open: Option<usize>,
    anchors: [Anchor; 2],
    menu_open: bool,
    menu_anchor: Anchor,
    closed: Vec<Dismiss>,
    menu_closed: Vec<Dismiss>,
    chosen: Rc<RefCell<Vec<&'static str>>>,
}

const NAMES: [&str; 2] = ["alpha", "beta"];

impl Render for Chips {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let this = cx.entity().downgrade();
        let chip = |index: usize, cx: &mut Context<Self>| {
            self.anchors[index].track(
                Button::new(format!("chips.{}", NAMES[index]), NAMES[index]).on_click(cx.listener(
                    move |chips, _, _, cx| {
                        chips.open = if chips.open == Some(index) {
                            None
                        } else {
                            Some(index)
                        };
                        cx.notify();
                    },
                )),
            )
        };
        let (alpha, beta) = (chip(0, cx), chip(1, cx));
        let mut popover = Popover::new("chips-popover")
            .open(self.open.is_some())
            .placement(Placement::new(Side::Top))
            .on_close(cx.listener(|chips, reason: &Dismiss, _, cx| {
                chips.closed.push(*reason);
                chips.open = None;
                cx.notify();
            }));
        if let Some(index) = self.open {
            let name = NAMES[index];
            let (menu_open, menu_anchor, chosen) = (
                self.menu_open,
                self.menu_anchor.clone(),
                self.chosen.clone(),
            );
            let this = this.clone();
            popover = popover
                .anchor(&self.anchors[index])
                .trigger(format!("chips.{name}"))
                .content(format!("chips.popover.{name}"), name, move |_, _| {
                    if index == 1 {
                        return div().w(px(160.)).h(px(60.)).into_any_element();
                    }
                    let (open_menu, close_menu) = (this.clone(), this.clone());
                    let pick = |id: &'static str| {
                        let chosen = chosen.clone();
                        move |_: &mut Window, _: &mut gpui_kit::App| chosen.borrow_mut().push(id)
                    };
                    div()
                        .w(px(240.))
                        .h(px(200.))
                        .child(
                            menu_anchor.track(Button::new("inner.trigger", "More").on_click(
                                move |_, _, cx| {
                                    open_menu
                                        .update(cx, |chips, cx| {
                                            chips.menu_open = !chips.menu_open;
                                            cx.notify();
                                        })
                                        .ok();
                                },
                            )),
                        )
                        .child(
                            Menu::new("inner-menu")
                                .open(menu_open)
                                .content(
                                    "inner.menu",
                                    "More",
                                    vec![
                                        Action::new("copy", "Copy").on_select(pick("copy")).into(),
                                        Action::new("paste", "Paste")
                                            .on_select(pick("paste"))
                                            .into(),
                                    ],
                                )
                                .anchor(&menu_anchor)
                                .trigger("inner.trigger")
                                .on_close(move |reason, _, cx| {
                                    let reason = *reason;
                                    close_menu
                                        .update(cx, |chips, cx| {
                                            chips.menu_closed.push(reason);
                                            chips.menu_open = false;
                                            cx.notify();
                                        })
                                        .ok();
                                }),
                        )
                        .into_any_element()
                });
        }
        div()
            .size_full()
            .bg(colors.surface)
            .child(
                div()
                    .absolute()
                    .left(px(100.))
                    .top(px(700.))
                    .flex()
                    .gap(px(40.))
                    .child(alpha)
                    .child(beta),
            )
            .child(popover)
    }
}

fn mount(cx: &TestAppContext) -> Harness<Chips> {
    Harness::mount(cx, Options::default(), |_, cx| {
        cx.new(|_| Chips {
            open: None,
            anchors: [Anchor::new(), Anchor::new()],
            menu_open: false,
            menu_anchor: Anchor::new(),
            closed: Vec::new(),
            menu_closed: Vec::new(),
            chosen: Rc::default(),
        })
    })
}

fn settle(ui: &mut Harness<Chips>, time: Duration) {
    ui.frame();
    ui.advance(time);
}

#[gpui_kit::test]
fn a_popover_hangs_above_its_chip_holds_the_keyboard_and_closes_on_escape(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click("chips.alpha");
    settle(&mut ui, SETTLED);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let (chip, popover) = (
        tree.expect("chips.alpha").bounds,
        tree.expect("chips.popover.alpha"),
    );
    assert_eq!(popover.role, Role::Dialog);
    assert!(popover.states.focused, "the popover holds the keyboard");
    assert_eq!(popover.bounds.x, chip.x);
    assert_eq!(
        popover.bounds.y + popover.bounds.height,
        chip.y - space::SM.as_f32()
    );

    ui.press("escape");
    assert_eq!(ui.read(|chips, _| chips.closed.clone()), [Dismiss::Escape]);
    settle(&mut ui, SETTLED);
    let tree = ui.frame();
    assert!(!tree.contains("chips.popover.alpha"));
    assert!(tree.expect("chips.alpha").states.focused);
}

#[gpui_kit::test]
fn a_menu_opened_in_a_popover_is_drawn_above_it_and_keeps_it_open(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click("chips.alpha");
    settle(&mut ui, SETTLED);
    ui.click("inner.trigger");
    settle(&mut ui, SETTLED);
    let tree = ui.frame();
    let (popover, copy) = (
        tree.expect("chips.popover.alpha").bounds,
        tree.expect("inner.menu.item.copy").bounds,
    );
    assert!(
        popover.contains(copy.center()),
        "the menu lies over the popover: {copy:?} in {popover:?}"
    );
    ui.click("inner.menu.item.copy");
    assert_eq!(*ui.read(|chips, _| chips.chosen.clone()).borrow(), ["copy"]);
    assert!(ui.read(|chips, _| chips.closed.is_empty()));

    // Escape closes the menu first, then the popover.
    ui.click("inner.trigger");
    settle(&mut ui, SETTLED);
    ui.press("escape");
    assert_eq!(
        ui.read(|chips, _| chips.menu_closed.clone()),
        [Dismiss::Chosen, Dismiss::Escape]
    );
    assert!(ui.read(|chips, _| chips.closed.is_empty()));
    settle(&mut ui, SETTLED);
    assert!(ui.find("inner.trigger").states.focused);

    // A press in the menu keeps the popover; one outside both closes both.
    ui.click("inner.trigger");
    settle(&mut ui, SETTLED);
    let paste = ui.find("inner.menu.item.paste").bounds;
    ui.hover(paste.center());
    assert!(ui.read(|chips, _| chips.closed.is_empty()));
    ui.click(point(px(900.), px(100.)));
    assert_eq!(ui.read(|chips, _| chips.closed.clone()), [Dismiss::Outside]);
    assert_eq!(
        ui.read(|chips, _| chips.menu_closed.clone()),
        [Dismiss::Chosen, Dismiss::Escape, Dismiss::Outside]
    );
}

/// The surface's chrome: the widest quad painted in its colour.
fn chrome(ui: &mut Harness<Chips>) -> testkit::Paint {
    let overlay = ui.read(|_, cx| cx.theme().colors.overlay);
    ui.paint()
        .into_iter()
        .filter(|paint| {
            paint.fill.is_some_and(|fill| {
                fill.a > 0. && testkit::same_color(Hsla { a: 1., ..fill }, overlay, 0.01)
            })
        })
        .max_by(|a, b| a.bounds.width.total_cmp(&b.bounds.width))
        .expect("the surface is painted")
}

#[gpui_kit::test]
fn one_popover_shared_by_two_chips_glides_from_one_to_the_other(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click("chips.alpha");
    settle(&mut ui, SETTLED);
    let alpha = chrome(&mut ui).bounds;

    // A press on the other chip closes the popover, its click reopens it there.
    ui.click("chips.beta");
    let start = chrome(&mut ui).bounds;
    assert!(ui.frame().contains("chips.popover.beta"));
    assert!(
        !ui.frame().contains("chips.popover.alpha"),
        "the old content takes no input"
    );
    assert_eq!(
        (start.x, start.width),
        (alpha.x, alpha.width),
        "it starts where it was"
    );
    ui.advance(GLIDE / 2);
    let midway = chrome(&mut ui).bounds;
    ui.advance(GLIDE / 2);
    let beta = chrome(&mut ui).bounds;
    let chip = ui.find("chips.beta").bounds;
    assert_eq!(beta.x, chip.x, "it lands on the second chip");
    assert_eq!((beta.width, beta.height), (160. + 8., 60. + 8.));
    assert!(alpha.x < midway.x && midway.x < beta.x, "{midway:?}");
    assert!(beta.width < midway.width && midway.width < alpha.width);

    // Under reduced motion it moves at once.
    ui.cx()
        .update(|cx| motion::set_preference(Preference::Reduce, cx));
    ui.update(|chips, _, cx| {
        chips.open = Some(0);
        cx.notify();
    });
    assert_eq!(chrome(&mut ui).bounds.x, alpha.x);
}
