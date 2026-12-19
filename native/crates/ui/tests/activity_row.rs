//! The transcript's activity rows in a window: a header that folds from the
//! pointer and the keyboard with its washes and its ring, its working mark
//! in place of the chevron, a call line's states and inks, and the earlier
//! line (F-091, F-092).

use gpui_kit::prelude::*;
use gpui_kit::{
    Context, IntoElement, Pixels, Point, Render, Rgba, TestAppContext, Window, div, point, px,
};
use std::time::Duration;
use ui::activity_row::{
    ActivityDetails, ActivityHeader, CallLine, CallState, EarlierLine, call_glyph,
};
use ui::automation::Role;
use ui::testkit::{Harness, Options, same_color};
use ui::{ActiveTheme as _, Colors, IconName, tokens};

const HEADER: &str = "pane.1.tools.c1";
const MARK: &str = "pane.1.tools.c1.mark";
const CALL: &str = "pane.1.tool.c1";
const EARLIER: &str = "pane.1.tools.c1.earlier";
/// An empty point of the window, where only the ground shows.
const GROUND: Point<Pixels> = point(px(390.), px(390.));

/// A group with its header, and what it asked for.
#[derive(Default)]
struct Group {
    expanded: bool,
    working: bool,
    toggles: Vec<bool>,
    reveals: usize,
}

impl Render for Group {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let reveal = cx.entity();
        div()
            .w(px(360.))
            .p(px(16.))
            .flex()
            .flex_col()
            .child(
                ActivityHeader::new(HEADER, "Ran 2 commands, read a file")
                    .node_label("Ran 2 commands, read a file. 1 failed")
                    .failure(Some("1 failed".into()))
                    .clock(self.working.then(|| "12s".into()))
                    .expanded(self.expanded)
                    .working(self.working)
                    .command("tools.toggle")
                    .on_toggle(move |open, _, cx| {
                        this.update(cx, |group, cx| {
                            group.toggles.push(open);
                            group.expanded = open;
                            cx.notify();
                        })
                    }),
            )
            .when(self.expanded, |column| {
                column.child(
                    ActivityDetails::new()
                        .child(
                            EarlierLine::new(EARLIER, 3, 3)
                                .command("tools.earlier")
                                .on_reveal(move |_, _, cx| {
                                    reveal.update(cx, |group, cx| {
                                        group.reveals += 1;
                                        cx.notify();
                                    })
                                }),
                        )
                        .child(
                            CallLine::new(CALL, IconName::Terminal, "cargo test", "bash")
                                .state(if self.working {
                                    CallState::Running
                                } else {
                                    CallState::Failed("exit 101".into())
                                })
                                .clock(self.working.then(|| "12s".into())),
                        ),
                )
            })
    }
}

fn mount(cx: &TestAppContext, group: Group) -> Harness<Group> {
    Harness::mount(cx, Options::new(400., 400.), |_, cx| cx.new(|_| group))
}

fn colors<V: 'static>(ui: &mut Harness<V>) -> Colors {
    ui.read(|_, cx| cx.theme().colors)
}

fn settle<V: 'static>(ui: &mut Harness<V>) {
    ui.frame();
    ui.advance(Duration::from_millis(1000));
}

/// `top` over `below`, with straight alpha, as the frame composes them.
fn over(below: Rgba, top: Rgba) -> Rgba {
    let alpha = top.a + below.a * (1. - top.a);
    if alpha <= 0. {
        return Rgba::default();
    }
    let channel = |top_channel: f32, below_channel: f32| {
        (top_channel * top.a + below_channel * below.a * (1. - top.a)) / alpha
    };
    Rgba {
        r: channel(top.r, below.r),
        g: channel(top.g, below.g),
        b: channel(top.b, below.b),
        a: alpha,
    }
}

#[track_caller]
fn assert_wash<V: 'static>(ui: &mut Harness<V>, alpha: f32) {
    let colors = colors(ui);
    let below = ui.fill_at(GROUND);
    let expected = over(below, Rgba::from(colors.ink.opacity(alpha)));
    let painted = ui.fill_at(HEADER);
    assert!(
        same_color(painted, expected, 0.004),
        "painted {painted:?}, expected the ink at {alpha} over {below:?}"
    );
}

#[gpui_kit::test]
fn the_header_is_a_button_with_its_sentence_and_its_failures(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Group::default());
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let header = tree.expect(HEADER);
    assert_eq!(header.role, Role::Button);
    assert_eq!(&*header.label, "Ran 2 commands, read a file. 1 failed");
    assert_eq!(header.command.as_deref(), Some("tools.toggle"));
    assert!(!header.states.expanded && !header.states.busy);
    // At least the header's height (TRC-23).
    assert!(header.bounds.height >= ui::metrics::ACTIVITY_ROW.as_f32());
    assert!(!tree.contains(MARK), "at rest the chevron leads");
}

#[gpui_kit::test]
fn a_click_folds_and_unfolds_with_the_washes(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Group::default());
    settle(&mut ui);
    assert_wash(&mut ui, 0.);
    ui.hover(HEADER);
    settle(&mut ui);
    let state = colors(&mut ui).state;
    assert!(ui.find(HEADER).states.hovered);
    assert_wash(&mut ui, state.hover);
    ui.click(HEADER);
    assert!(ui.find(HEADER).states.expanded);
    assert!(ui.frame().contains(CALL));
    ui.click(HEADER);
    assert!(!ui.find(HEADER).states.expanded);
    assert_eq!(ui.read(|group, _| group.toggles.clone()), [true, false]);
}

#[gpui_kit::test]
fn the_keyboard_reaches_the_header_and_folds_it_with_a_ring(cx: &mut TestAppContext) {
    // D-064: the header takes the keyboard.
    let mut ui = mount(cx, Group::default());
    ui.press("tab");
    let header = ui.find(HEADER);
    assert!(header.states.focused && header.states.focus_visible);
    ui.press("enter");
    assert!(ui.find(HEADER).states.expanded);
    ui.press("space");
    assert!(!ui.find(HEADER).states.expanded);
    ui.press("right");
    assert!(ui.find(HEADER).states.expanded);
    ui.press("left");
    assert!(!ui.find(HEADER).states.expanded);
    // The ring: the focus colour around the header, once it faded in.
    settle(&mut ui);
    let bounds = ui.find(HEADER).bounds;
    let ring_color = colors(&mut ui).focus_ring;
    let width = tokens::FOCUS_RING.as_f32();
    let ring = ui.paint().into_iter().find(|paint| {
        paint.border_widths == [width; 4] && (paint.bounds.x - (bounds.x - width)).abs() < 0.01
    });
    assert!(same_color(
        ring.expect("a ring").border_color,
        ring_color,
        0.004
    ));
}

#[gpui_kit::test]
fn a_click_focuses_without_a_ring(cx: &mut TestAppContext) {
    let mut ui = mount(cx, Group::default());
    ui.click(HEADER);
    let header = ui.find(HEADER);
    assert!(header.states.focused && !header.states.focus_visible);
}

#[gpui_kit::test]
fn a_working_group_breathes_the_working_mark_never_the_waiting_hue(cx: &mut TestAppContext) {
    // D-027: work is the working mark's green, never the amber of "needs you".
    let mut ui = mount(
        cx,
        Group {
            working: true,
            ..Group::default()
        },
    );
    let tree = ui.frame();
    let header = tree.expect(HEADER);
    assert!(header.states.busy);
    let mark = tree.expect(MARK);
    assert_eq!(mark.role, Role::Status);
    assert_eq!(mark.value.as_deref(), Some("working"));
    let colors = colors(&mut ui);
    let dots: Vec<_> = ui
        .paint_within(MARK)
        .into_iter()
        .filter_map(|paint| paint.fill)
        .filter(|fill| fill.a > 0.)
        .collect();
    assert!(!dots.is_empty(), "the mark paints its dot");
    for dot in dots {
        assert!(!same_color(dot, colors.waiting, 0.05), "{dot:?}");
    }
    // A running call is a step brighter than at rest, not amber either.
    let ink = ui.read(|_, cx| call_glyph(IconName::Terminal, &CallState::Running, cx));
    assert_eq!(ink, (IconName::Terminal, colors.text_secondary));
    assert_ne!(ink.1, colors.waiting);
}

#[gpui_kit::test]
fn a_call_line_reads_its_line_its_tool_and_its_failure(cx: &mut TestAppContext) {
    let mut ui = mount(
        cx,
        Group {
            expanded: true,
            ..Group::default()
        },
    );
    let tree = ui.frame();
    let call = tree.expect(CALL);
    assert_eq!(call.role, Role::Text);
    assert_eq!(&*call.label, "cargo test");
    assert_eq!(call.description.as_deref(), Some("bash"));
    assert_eq!(call.value.as_deref(), Some("exit 101"));
    assert!(!call.states.busy);
    let colors = colors(&mut ui);
    let failed =
        ui.read(|_, cx| call_glyph(IconName::Terminal, &CallState::Failed("x".into()), cx));
    assert_eq!(failed, (IconName::CircleAlert, colors.danger));
    let rest = ui.read(|_, cx| call_glyph(IconName::Terminal, &CallState::Rest, cx));
    assert_eq!(rest, (IconName::Terminal, colors.text_tertiary));

    // Running: busy.
    ui.update(|group, _, cx| {
        group.working = true;
        cx.notify();
    });
    assert!(ui.find(CALL).states.busy);
}

#[gpui_kit::test]
fn the_earlier_line_is_a_button_that_reveals(cx: &mut TestAppContext) {
    let mut ui = mount(
        cx,
        Group {
            expanded: true,
            ..Group::default()
        },
    );
    let earlier = ui.find(EARLIER);
    assert_eq!(earlier.role, Role::Button);
    assert_eq!(&*earlier.label, "Show 3 earlier calls, 3 total earlier");
    assert_eq!(earlier.command.as_deref(), Some("tools.earlier"));
    ui.click(EARLIER);
    assert_eq!(ui.read(|group, _| group.reveals), 1);
    ui.hover(EARLIER);
    assert!(ui.find(EARLIER).states.hovered);
}
