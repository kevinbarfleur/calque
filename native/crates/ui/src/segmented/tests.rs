//! The segmented control in a window, driven as a person drives it: its tab
//! stop and keys, its states and fills, the indicator's glide, its layouts,
//! its nodes, and what a screen reader hears.

use super::{Segment, Segmented};
use crate::automation::{Role, Tree};
use crate::motion::{self, Preference, duration, springs};
use crate::testkit::{self, Harness, Options, Paint};
use crate::theme::{ActiveTheme as _, Colors, over};
use crate::tokens::{ControlSize, radius, segmented as geometry};
use crate::{Button, IconName};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, Context, IntoElement, MouseButton, ParentElement as _, Pixels, Render,
    Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

/// A segmented control between two buttons, recording every change it asks
/// for. Its fields are what the test arranges.
struct Demo {
    segments: Vec<Segment>,
    selected: Option<usize>,
    disabled: bool,
    stretch: bool,
    icons_only: bool,
    /// The width of the row holding the control, when it is constrained.
    width: Option<Pixels>,
    changes: Vec<usize>,
}

fn tabs() -> Vec<Segment> {
    vec![
        Segment::new("chat", "Chat"),
        Segment::new("terminal", "Terminal"),
        Segment::new("changes", "Changes"),
    ]
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let control = Segmented::new("pane.1.tabs", "Pane view", self.segments.clone())
            .selection(self.selected)
            .disabled(self.disabled)
            .stretch(self.stretch)
            .icons_only(self.icons_only)
            .command("pane.tab")
            .on_change(move |index, _, cx| {
                this.update(cx, |demo, cx| {
                    demo.selected = Some(index);
                    demo.changes.push(index);
                    cx.notify();
                })
                .ok();
            });
        // An opaque ground, so painted fills compose as the screen shows them.
        div()
            .size_full()
            .bg(cx.theme().colors.surface)
            .p(px(20.))
            .flex()
            .items_start()
            .gap(px(8.))
            .child(Button::new("before", "Before"))
            .child(
                div()
                    .flex()
                    .map(|row| match self.width {
                        Some(width) => row.w(width),
                        None => row,
                    })
                    .child(control),
            )
            .child(Button::new("after", "After"))
    }
}

fn mount_with(cx: &TestAppContext, arrange: impl FnOnce(&mut Demo)) -> Harness<Demo> {
    let mut demo = Demo {
        segments: tabs(),
        selected: Some(0),
        disabled: false,
        stretch: false,
        icons_only: false,
        width: None,
        changes: Vec::new(),
    };
    arrange(&mut demo);
    Harness::mount(cx, Options::new(800., 200.), |_, cx| cx.new(|_| demo))
}

fn mount(cx: &TestAppContext, selected: usize) -> Harness<Demo> {
    mount_with(cx, |demo| demo.selected = Some(selected))
}

fn focused(ui: &mut Harness<Demo>) -> Option<String> {
    ui.frame()
        .nodes
        .iter()
        .find(|node| node.states.focused)
        .map(|node| node.id.to_string())
}

fn changes(ui: &mut Harness<Demo>) -> Vec<usize> {
    ui.read(|demo, _| demo.changes.clone())
}

fn segment(key: &str) -> String {
    format!("pane.1.tabs.{key}")
}

fn colors(ui: &mut Harness<Demo>) -> Colors {
    ui.read(|_, cx| cx.theme().colors)
}

/// The indicator as last painted, at its full strength: the quad of the
/// indicator colour within the control. A segment's hover and press washes
/// are the same ink at other strengths.
fn indicator(ui: &mut Harness<Demo>) -> Option<Paint> {
    let color = colors(ui).indicator;
    indicator_where(ui, |alpha| (alpha - color.a).abs() < 0.005)
}

/// The indicator while it fades, when no segment is washed.
fn fading_indicator(ui: &mut Harness<Demo>) -> Option<Paint> {
    indicator_where(ui, |alpha| alpha > 0.)
}

fn indicator_where(ui: &mut Harness<Demo>, strength: impl Fn(f32) -> bool) -> Option<Paint> {
    let color = colors(ui).indicator;
    ui.paint_within("pane.1.tabs").into_iter().find(|paint| {
        paint.fill.is_some_and(|fill| {
            strength(fill.a)
                && testkit::same_color(gpui_kit::Hsla { a: color.a, ..fill }, color, 0.01)
                && paint.corner_radii[0] == radius::CONTROL.as_f32()
        })
    })
}

/// D-065: each segment of the pane tabs was its own tab stop, so Tab crossed
/// three stops per pane header, and the arrows did nothing.
#[gpui_kit::test]
fn the_pane_tabs_are_one_tab_stop_that_the_arrows_move_through(cx: &mut TestAppContext) {
    let mut ui = mount(cx, 1);
    ui.press("tab");
    assert_eq!(focused(&mut ui).as_deref(), Some("before"));
    // Tab enters on the selected segment, and the next Tab leaves the control.
    ui.press("tab");
    assert_eq!(focused(&mut ui).as_deref(), Some("pane.1.tabs.terminal"));
    ui.press("tab");
    assert_eq!(focused(&mut ui).as_deref(), Some("after"));
    ui.press("shift-tab");
    assert_eq!(focused(&mut ui).as_deref(), Some("pane.1.tabs.terminal"));

    // The arrows select and move the keyboard with the selection, wrapping.
    ui.press("right");
    assert_eq!(focused(&mut ui).as_deref(), Some("pane.1.tabs.changes"));
    ui.press("right");
    assert_eq!(focused(&mut ui).as_deref(), Some("pane.1.tabs.chat"));
    ui.press("left");
    assert_eq!(focused(&mut ui).as_deref(), Some("pane.1.tabs.changes"));
    assert_eq!(changes(&mut ui), [2, 0, 2]);
}

#[gpui_kit::test]
fn up_down_home_and_end_choose_and_the_focus_ring_shows_for_the_keyboard_only(
    cx: &mut TestAppContext,
) {
    let mut ui = mount(cx, 0);
    ui.press("tab tab");
    let tree = ui.frame();
    let chat = tree.expect(&segment("chat"));
    assert!(chat.states.focused && chat.states.focus_visible);
    ui.press("end");
    assert_eq!(focused(&mut ui), Some(segment("changes")));
    ui.press("home");
    assert_eq!(focused(&mut ui), Some(segment("chat")));
    ui.press("down");
    assert_eq!(focused(&mut ui), Some(segment("terminal")));
    ui.press("up");
    assert_eq!(focused(&mut ui), Some(segment("chat")));
    assert_eq!(changes(&mut ui), [2, 0, 1, 0]);
    let tree = ui.frame();
    assert!(tree.expect(&segment("chat")).states.selected);
    assert_eq!(tree.expect("pane.1.tabs").value.as_deref(), Some("Chat"));

    // A click chooses and focuses the segment without the ring.
    ui.click(segment("changes").as_str());
    let changes_node = ui.find(&segment("changes"));
    assert!(changes_node.states.selected && changes_node.states.focused);
    assert!(!changes_node.states.focus_visible);
}

#[gpui_kit::test]
fn space_and_enter_choose_the_focused_segment_and_the_selected_one_asks_nothing(
    cx: &mut TestAppContext,
) {
    let mut ui = mount(cx, 0);
    // A click on the segment already selected asks for nothing.
    ui.click(segment("chat").as_str());
    assert_eq!(changes(&mut ui), Vec::<usize>::new());
    // Space and Enter on a focused segment choose it, as a click does.
    ui.press("tab tab");
    ui.click(segment("terminal").as_str());
    assert_eq!(changes(&mut ui), [1]);
    ui.update(|demo, _, cx| {
        demo.selected = Some(0);
        cx.notify();
    });
    ui.press("space");
    assert_eq!(changes(&mut ui), [1, 1]);
    ui.update(|demo, _, cx| {
        demo.selected = Some(0);
        cx.notify();
    });
    ui.press("enter");
    assert_eq!(changes(&mut ui), [1, 1, 1]);
}

#[gpui_kit::test]
fn a_disabled_segment_is_skipped_and_takes_no_input(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |demo| {
        demo.segments[1] = Segment::new("terminal", "Terminal").disabled(true);
    });
    let tree = ui.frame();
    let terminal = tree.expect(&segment("terminal"));
    assert!(terminal.states.disabled);
    ui.hover(segment("terminal").as_str());
    assert!(!ui.find(&segment("terminal")).states.hovered);
    ui.click(segment("terminal").as_str());
    assert_eq!(changes(&mut ui), Vec::<usize>::new());
    // The arrows step over it, both ways.
    ui.press("tab tab");
    ui.press("right");
    assert_eq!(focused(&mut ui), Some(segment("changes")));
    ui.press("left");
    assert_eq!(focused(&mut ui), Some(segment("chat")));
    assert_eq!(changes(&mut ui), [2, 0]);
    // Drawn at the disabled opacity: its label is the only part it paints,
    // so its plate under the pointer stays empty.
    let colors = colors(&mut ui);
    let plate = ui.fill_at(segment("terminal").as_str());
    let track = over(colors.wash(colors.state.plate), colors.surface);
    assert!(testkit::same_color(plate, track, 0.01), "{plate:?}");
}

#[gpui_kit::test]
fn a_disabled_control_is_no_tab_stop_at_all(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |demo| demo.disabled = true);
    let tree = ui.frame();
    assert!(tree.expect("pane.1.tabs").states.disabled);
    assert!(
        tree.children("pane.1.tabs")
            .all(|node| node.states.disabled)
    );
    ui.press("tab tab");
    assert_eq!(focused(&mut ui).as_deref(), Some("after"));
    ui.click(segment("changes").as_str());
    assert_eq!(changes(&mut ui), Vec::<usize>::new());
}

#[gpui_kit::test]
fn an_unanswered_control_shows_no_indicator_until_a_choice_lands(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |demo| demo.selected = None);
    let tree = ui.frame();
    assert_eq!(tree.expect("pane.1.tabs").value, None);
    assert!(
        tree.children("pane.1.tabs")
            .all(|node| !node.states.selected)
    );
    assert!(indicator(&mut ui).is_none());
    // The keyboard enters on the first segment and chooses with the arrows.
    ui.press("tab tab");
    assert_eq!(focused(&mut ui), Some(segment("chat")));
    ui.press("right");
    assert_eq!(changes(&mut ui), [1]);
    ui.frame();
    // The indicator fades in under the choice, in place, on the colour timing.
    ui.advance(duration::STATE_COLOR / 2);
    let terminal = ui.find(&segment("terminal")).bounds;
    let arriving = fading_indicator(&mut ui).expect("the indicator fades in");
    assert_eq!(arriving.bounds.x, terminal.x, "no glide from elsewhere");
    let full = colors(&mut ui).indicator.a;
    let alpha = arriving.fill.unwrap().a;
    assert!(alpha > 0. && alpha < full, "{alpha}");
    ui.advance(duration::STATE_COLOR);
    assert!(indicator(&mut ui).is_some(), "at full strength");

    // Withdrawn again, the indicator fades out where it stood.
    ui.update(|demo, _, cx| {
        demo.selected = None;
        cx.notify();
    });
    ui.frame();
    ui.advance(duration::STATE_COLOR / 2);
    let leaving = fading_indicator(&mut ui).expect("still drawn while it fades");
    assert_eq!(leaving.bounds.x, terminal.x);
    ui.advance(duration::STATE_COLOR);
    assert!(fading_indicator(&mut ui).is_none());
}

#[gpui_kit::test]
fn the_indicator_glides_on_the_pill_timing_and_redirects(cx: &mut TestAppContext) {
    let mut ui = mount(cx, 0);
    let tree = ui.frame();
    let chat = tree.expect(&segment("chat")).bounds;
    let changes_bounds = tree.expect(&segment("changes")).bounds;
    let start = indicator(&mut ui)
        .expect("drawn under the selection")
        .bounds;
    assert_eq!((start.x, start.width), (chat.x, chat.width));
    assert_eq!(start.height, chat.height);

    // From the keyboard, so no segment carries a hover or press wash.
    ui.press("tab tab");
    ui.press("end");
    let at_press = indicator(&mut ui).unwrap().bounds.x;
    assert_eq!(at_press, chat.x, "it starts from where it stood");
    let travel = changes_bounds.x - chat.x;
    ui.advance(duration::PILL / 4);
    let early = indicator(&mut ui).unwrap().bounds.x;
    assert!(early > chat.x && early < changes_bounds.x, "{early}");
    // A spring that arrives in the pill's 220 ms: all but 1 percent there.
    ui.advance(duration::PILL - duration::PILL / 4);
    let arrived = indicator(&mut ui).unwrap().bounds;
    let left = changes_bounds.x - arrived.x;
    assert!(
        left >= 0. && left <= travel * springs::ARRIVAL + 0.5,
        "{left} of {travel}"
    );
    ui.advance(duration::PILL);
    let settled = indicator(&mut ui).unwrap().bounds;
    assert_eq!(
        (settled.x, settled.width),
        (changes_bounds.x, changes_bounds.width)
    );

    // Sent back, then elsewhere on its way, it turns from where it is
    // instead of jumping.
    ui.press("home");
    ui.frame();
    ui.advance(duration::PILL / 4);
    let turning = indicator(&mut ui).unwrap().bounds.x;
    assert!(turning > chat.x && turning < changes_bounds.x, "{turning}");
    ui.press("right");
    let redirected = indicator(&mut ui).unwrap().bounds.x;
    assert!(
        (redirected - turning).abs() < travel / 4.,
        "{redirected} from {turning}"
    );
}

#[gpui_kit::test]
fn under_reduced_motion_the_indicator_takes_its_place_at_once(cx: &mut TestAppContext) {
    let mut ui = mount(cx, 0);
    ui.cx()
        .update(|cx| motion::set_preference(Preference::Reduce, cx));
    ui.frame();
    ui.click(segment("changes").as_str());
    ui.frame();
    let target = ui.find(&segment("changes")).bounds;
    let now = indicator(&mut ui).unwrap().bounds;
    assert_eq!((now.x, now.width), (target.x, target.width));
}

#[gpui_kit::test]
fn hover_and_press_wash_a_segment_that_is_not_selected(cx: &mut TestAppContext) {
    let mut ui = mount(cx, 0);
    let colors = colors(&mut ui);
    let track = over(colors.wash(colors.state.plate), colors.surface);
    let washed = |alpha: f32| over(colors.wash(alpha), track);
    let rest = ui.fill_at(segment("terminal").as_str());
    assert!(testkit::same_color(rest, track, 0.01), "{rest:?}");

    ui.hover(segment("terminal").as_str());
    ui.advance(duration::HOVER_IN);
    let node = ui.find(&segment("terminal"));
    assert!(node.states.hovered && !node.states.pressed);
    let hovered = ui.fill_at(segment("terminal").as_str());
    let expected = washed(colors.state.hover);
    assert!(testkit::same_color(hovered, expected, 0.01), "{hovered:?}");

    ui.mouse_down(segment("terminal").as_str(), MouseButton::Left);
    let node = ui.find(&segment("terminal"));
    assert!(node.states.pressed);
    let pressed = ui.fill_at(segment("terminal").as_str());
    let expected = washed(colors.state.pressed);
    assert!(testkit::same_color(pressed, expected, 0.01), "{pressed:?}");
    ui.mouse_up(segment("terminal").as_str(), MouseButton::Left);
    assert_eq!(changes(&mut ui), [1]);
}

#[gpui_kit::test]
fn the_track_and_segments_take_their_tokens(cx: &mut TestAppContext) {
    let mut ui = mount(cx, 0);
    let tree = ui.frame();
    let track = tree.expect("pane.1.tabs").bounds;
    assert_eq!(track.height, ControlSize::Medium.height().as_f32());
    let inset = geometry::INSET.as_f32();
    let chat = tree.expect(&segment("chat")).bounds;
    let terminal = tree.expect(&segment("terminal")).bounds;
    assert_eq!(chat.x - track.x, inset);
    assert_eq!(chat.y - track.y, inset);
    assert_eq!(chat.height, track.height - inset * 2.);
    assert_eq!(terminal.x - (chat.x + chat.width), inset);
}

#[gpui_kit::test]
fn glyphs_and_badges_take_their_slots_and_a_glyph_alone_keeps_the_label(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |demo| {
        demo.segments = vec![
            Segment::new("chat", "Chat").icon(IconName::MessageSquare),
            Segment::new("terminal", "Terminal").icon(IconName::SquareTerminal),
            Segment::new("changes", "Changes").badge(3),
        ];
    });
    let tree = ui.frame();
    let labelled = tree.expect(&segment("chat")).bounds.width;
    let changes_node = tree.expect(&segment("changes"));
    assert_eq!(changes_node.value.as_deref(), Some("3"));
    assert_eq!(tree.expect(&segment("chat")).value, None);

    ui.update(|demo, _, cx| {
        demo.icons_only = true;
        cx.notify();
    });
    let tree = ui.frame();
    let chat = tree.expect(&segment("chat"));
    assert_eq!(chat.label, "Chat", "the label stays its name");
    // SH-44: a 16 px glyph with 7 px at either side.
    let alone = crate::tokens::glyph::LG.as_f32() + geometry::ICON_PADDING_X.as_f32() * 2.;
    assert_eq!(chat.bounds.width, alone);
    assert!(chat.bounds.width < labelled);
    // A segment without a glyph keeps its label, and its badge.
    let changes_node = tree.expect(&segment("changes"));
    assert!(changes_node.bounds.width > alone);
    assert_eq!(changes_node.value.as_deref(), Some("3"));
}

#[gpui_kit::test]
fn a_stretched_control_fills_its_row_with_equal_segments(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |demo| {
        demo.stretch = true;
        demo.width = Some(px(300.));
    });
    let tree = ui.frame();
    let track = tree.expect("pane.1.tabs").bounds;
    assert_eq!(track.width, 300.);
    let widths: Vec<f32> = tree
        .children("pane.1.tabs")
        .map(|node| node.bounds.width)
        .collect();
    let inset = geometry::INSET.as_f32();
    let each = (300. - inset * 4.) / 3.;
    for width in &widths {
        assert!((width - each).abs() < 0.5, "{widths:?}");
    }
    // The indicator spans the selected segment.
    let first = tree.expect(&segment("chat")).bounds;
    let drawn = indicator(&mut ui).unwrap().bounds;
    assert!((drawn.width - first.width).abs() < 0.5);
}

#[gpui_kit::test]
fn a_track_too_narrow_scrolls_and_the_keyboard_brings_a_segment_into_view(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |demo| {
        demo.width = Some(px(120.));
        demo.segments = (0..6)
            .map(|index| Segment::new(format!("s{index}"), format!("Choice {index}")))
            .collect();
    });
    let tree = ui.frame();
    let track = tree.expect("pane.1.tabs").bounds;
    assert_eq!(track.width, 120., "the track yields to its row");
    assert!(tree.expect(&segment("s5")).states.clipped);
    assert!(!tree.expect(&segment("s0")).states.clipped);
    ui.press("tab tab");
    ui.press("end");
    let tree = ui.frame();
    let last = tree.expect(&segment("s5"));
    assert!(!last.states.clipped && last.states.focused);
    assert!(last.bounds.x + last.bounds.width <= track.x + track.width + 0.5);
    assert!(tree.expect(&segment("s0")).states.clipped);
    ui.press("home");
    let tree = ui.frame();
    assert!(!tree.expect(&segment("s0")).states.clipped);
    assert_eq!(
        tree.expect(&segment("s0")).bounds.x,
        track.x + geometry::INSET.as_f32()
    );
}

#[gpui_kit::test]
fn the_tree_names_the_control_and_each_segment(cx: &mut TestAppContext) {
    let mut ui = mount(cx, 1);
    let tree: Tree = ui.frame();
    tree.assert_no_conflicts();
    let group = tree.expect("pane.1.tabs");
    assert_eq!(group.role, Role::SegmentedControl);
    assert_eq!(group.label, "Pane view");
    assert_eq!(group.value.as_deref(), Some("Terminal"));
    let options: Vec<(&str, &str, bool, Option<&str>)> = tree
        .children("pane.1.tabs")
        .map(|node| {
            (
                &*node.id,
                &*node.label,
                node.states.selected,
                node.command.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        options,
        [
            ("pane.1.tabs.chat", "Chat", false, Some("pane.tab")),
            ("pane.1.tabs.terminal", "Terminal", true, Some("pane.tab")),
            ("pane.1.tabs.changes", "Changes", false, Some("pane.tab")),
        ]
    );
    assert!(
        tree.children("pane.1.tabs")
            .all(|node| node.role == Role::SegmentedOption)
    );
}

#[gpui_kit::test]
fn a_segment_names_its_own_command_over_the_controls(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |demo| {
        demo.segments = vec![
            Segment::new("chat", "Chat").command("section.chats"),
            Segment::new("terminal", "Terminal"),
            Segment::new("changes", "Changes").command("section.code"),
        ];
    });
    let tree = ui.frame();
    let commands: Vec<(&str, Option<&str>)> = tree
        .children("pane.1.tabs")
        .map(|node| (&*node.id, node.command.as_deref()))
        .collect();
    assert_eq!(
        commands,
        [
            ("pane.1.tabs.chat", Some("section.chats")),
            ("pane.1.tabs.terminal", Some("pane.tab")),
            ("pane.1.tabs.changes", Some("section.code")),
        ]
    );
    // The control itself names no command of its own.
    assert_eq!(tree.expect("pane.1.tabs").command, None);
}

#[gpui_kit::test]
fn a_screen_reader_hears_a_radio_group_of_named_choices(cx: &mut TestAppContext) {
    let mut ui = mount(cx, 1);
    let window = ui.window();
    VisualTestContext::from_window(window, ui.cx()).simulate_accessibility_activation();
    ui.frame();
    ui.frame();
    let json = ui
        .cx()
        .update_window(window, |_, window, _| window.debug_a11y_tree_json())
        .unwrap()
        .expect("accessibility is active");
    let tree: serde_json::Value = serde_json::from_str(&json).unwrap();
    let mut heard: Vec<(String, String, Option<bool>)> = tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .map(|node| &node["aria"])
        .filter(|aria| matches!(aria["role"].as_str(), Some("RadioGroup" | "RadioButton")))
        .map(|aria| {
            (
                aria["role"].as_str().unwrap().to_string(),
                aria["label"].as_str().unwrap_or_default().to_string(),
                aria["selected"].as_bool(),
            )
        })
        .collect();
    heard.sort();
    assert_eq!(
        heard,
        [
            (
                "RadioButton".to_string(),
                "Changes".to_string(),
                Some(false)
            ),
            ("RadioButton".to_string(), "Chat".to_string(), Some(false)),
            (
                "RadioButton".to_string(),
                "Terminal".to_string(),
                Some(true)
            ),
            ("RadioGroup".to_string(), "Pane view".to_string(), None),
        ]
    );
}
