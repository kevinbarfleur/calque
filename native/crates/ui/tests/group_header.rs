//! A group's header in a window (ROW-19, LST-10): the folding button with
//! its count and chevron, its pointer and keyboard states, and the action
//! that shows on hover and keyboard focus only, read through the automation
//! tree and the painted fills.

use gpui_kit::prelude::*;
use gpui_kit::{
    ClickEvent, Context, IntoElement, KeyDownEvent, MouseButton, Pixels, Point, Render, Rgba,
    TestAppContext, VisualTestContext, Window, div, point, px,
};
use std::time::Duration;
use ui::automation::Role;
use ui::disclosure::DEBUG_SELECTOR;
use ui::group_header::{self, BAND};
use ui::motion::{self, Preference};
use ui::testkit::{Harness, Options, same_color};
use ui::tokens::session_row;
use ui::{ActiveTheme as _, Button, Colors, GroupHeader, Scheme};

const HEADER: &str = "list.group.atlas.header";
const NEW: &str = "list.group.atlas.new";
const HEADING: &str = "list.attention.header";
/// An empty point of the window, where only the ground shows.
const GROUND: Point<Pixels> = point(px(390.), px(390.));

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.51
}

/// Lets every fade and turn finish.
fn settle_motion<V: 'static>(ui: &mut Harness<V>) {
    ui.frame();
    ui.advance(ms(1000));
}

fn colors<V: 'static>(ui: &mut Harness<V>) -> Colors {
    ui.read(|_, cx| cx.theme().colors)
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

/// Whether a disclosure mark was painted in the last frame.
fn painted_mark<V: 'static>(ui: &mut Harness<V>) -> Option<gpui_kit::Bounds<Pixels>> {
    ui.frame();
    let window = ui.window();
    VisualTestContext::from_window(window, ui.cx()).debug_bounds(DEBUG_SELECTOR)
}

/// A list with a heading, a project's header that folds and starts chats,
/// and a button after it; with what the header asked for.
#[derive(Default)]
struct List {
    collapsed: bool,
    toggles: Vec<bool>,
    added: usize,
    passed: Vec<String>,
}

impl Render for List {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        let added = cx.entity();
        div()
            .w(px(300.))
            .p(px(8.))
            .flex()
            .flex_col()
            .on_key_down(cx.listener(|list, event: &KeyDownEvent, _, cx| {
                list.passed.push(event.keystroke.key.clone());
                cx.notify();
            }))
            .child(GroupHeader::new(HEADING, "Needs attention"))
            .child(
                GroupHeader::new(HEADER, "atlas, main")
                    .fold(self.collapsed, 12)
                    .command("project.collapse")
                    .on_toggle(move |open, _, cx| {
                        this.update(cx, |list, cx| {
                            list.toggles.push(open);
                            list.collapsed = !open;
                            cx.notify();
                        })
                    })
                    .action(
                        NEW,
                        "New chat in this project",
                        Some("chat.new_in_project".into()),
                        move |_, _, cx| {
                            added.update(cx, |list, cx| {
                                list.added += 1;
                                cx.notify();
                            })
                        },
                    ),
            )
            .child(
                Button::new("list.after", "After")
                    .on_click(cx.listener(|_, _: &ClickEvent, _, _| {})),
            )
    }
}

fn mount(cx: &TestAppContext) -> Harness<List> {
    mount_in(cx, Scheme::Dark)
}

fn mount_in(cx: &TestAppContext, scheme: Scheme) -> Harness<List> {
    let mut ui = Harness::mount(cx, Options::new(400., 400.).scheme(scheme), |_, cx| {
        cx.new(|_| List::default())
    });
    ui.cx()
        .update(|cx| motion::set_preference(Preference::Allow, cx));
    ui.frame();
    ui
}

#[gpui_kit::test]
fn the_header_takes_the_reference_geometry(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    assert_eq!(tree.unlabeled().count(), 0);

    // A header that does not fold is a heading, as before.
    let heading = tree.expect(HEADING);
    assert_eq!(heading.role, Role::Heading);
    assert!(close(heading.bounds.x, 8. + 14.), "{heading:?}");
    assert!(close(
        heading.bounds.y + heading.bounds.height,
        8. + 32. - 5.
    ));

    // ROW-19: the folding header's button is a 24 px band along the bottom
    // of its 32 px, from the list's edge; its label on the titles' edge.
    let header = tree.expect(HEADER);
    assert_eq!(header.role, Role::Button);
    assert_eq!(header.label, "atlas, main");
    assert_eq!(header.command.as_deref(), Some("project.collapse"));
    assert!(header.states.expanded);
    assert_eq!(header.description, None, "no count while expanded");
    assert_eq!(header.bounds.height, BAND.height().as_f32());
    assert!(close(header.bounds.x, 8.), "{header:?}");
    let bottom = 8. + 32. * 2.;
    assert!(close(header.bounds.y + header.bounds.height, bottom));
    assert_eq!(session_row::HEADER_HEIGHT, px(32.));
    // The next element starts under the 32 px header.
    let after = tree.expect("list.after");
    assert!(close(after.bounds.y, bottom), "{after:?}");
    // Expanded: the label alone, no chevron.
    assert!(painted_mark(&mut ui).is_none());
}

#[gpui_kit::test]
fn a_collapsed_header_shows_its_count_and_chevron(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.update(|list, _, cx| {
        list.collapsed = true;
        cx.notify();
    });
    let header = ui.find(HEADER);
    assert!(!header.states.expanded);
    assert_eq!(header.description.as_deref(), Some("12"));
    assert_eq!(group_header::count(12), "12");
    // The chevron at the button's end, 6 px from it, level with the label.
    let mark = painted_mark(&mut ui).expect("a chevron while collapsed");
    let right = header.bounds.x + header.bounds.width;
    assert!(close(
        mark.origin.x.as_f32() + mark.size.width.as_f32(),
        right - 6.
    ));
    assert!(mark.origin.y.as_f32() >= header.bounds.y);
}

#[gpui_kit::test]
fn a_click_on_the_label_or_the_count_folds_and_unfolds(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click(HEADER);
    assert_eq!(ui.read(|list, _| list.toggles.clone()), [false]);
    assert!(!ui.find(HEADER).states.expanded);
    // The count and the chevron sit in the same button.
    let header = ui.find(HEADER);
    let near_the_end = point(
        px(header.bounds.x + header.bounds.width - 10.),
        px(header.bounds.y + header.bounds.height / 2.),
    );
    ui.click(near_the_end);
    assert_eq!(ui.read(|list, _| list.toggles.clone()), [false, true]);
    assert!(ui.find(HEADER).states.expanded);
}

#[gpui_kit::test]
fn the_keyboard_folds_with_a_ring(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.press("tab");
    let header = ui.find(HEADER);
    assert!(header.states.focused && header.states.focus_visible);
    ui.press("enter");
    assert!(!ui.find(HEADER).states.expanded);
    ui.press("space");
    assert!(ui.find(HEADER).states.expanded);
    // Left collapses an expanded group, Right expands a collapsed one;
    // otherwise the arrow goes on to the list.
    ui.press("left");
    assert!(!ui.find(HEADER).states.expanded);
    ui.press("left");
    ui.press("right");
    assert!(ui.find(HEADER).states.expanded);
    ui.press("right");
    let (toggles, passed) = ui.read(|list, _| (list.toggles.clone(), list.passed.clone()));
    assert_eq!(toggles, [false, true, false, true]);
    let arrows: Vec<&str> = passed
        .iter()
        .map(String::as_str)
        .filter(|key| ["right", "left"].contains(key))
        .collect();
    assert_eq!(arrows, ["left", "right"]);
}

#[gpui_kit::test]
fn the_header_washes_under_the_pointer_and_presses_at_once(cx: &mut TestAppContext) {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let mut ui = mount_in(cx, scheme);
        let state = colors(&mut ui).state;
        assert_wash(&mut ui, 0.);
        ui.hover(HEADER);
        assert!(ui.find(HEADER).states.hovered);
        settle_motion(&mut ui);
        assert_wash(&mut ui, state.hover);

        ui.mouse_down(HEADER, MouseButton::Left);
        assert!(ui.find(HEADER).states.pressed);
        ui.frame();
        ui.advance(ms(16));
        assert_wash(&mut ui, state.pressed);
        ui.mouse_up(HEADER, MouseButton::Left);

        ui.hover(GROUND);
        settle_motion(&mut ui);
        assert_wash(&mut ui, 0.);
    }
}

#[gpui_kit::test]
fn the_action_shows_on_hover_only(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    assert!(!tree.contains(NEW), "hidden at rest");
    let header = tree.expect(HEADER);
    ui.hover(HEADER);
    let tree = ui.frame();
    let new = tree.expect(NEW);
    assert_eq!(new.role, Role::IconButton);
    assert_eq!(new.label, "New chat in this project");
    assert_eq!(new.command.as_deref(), Some("chat.new_in_project"));
    // Its place was kept: the header did not move or shrink.
    assert_eq!(tree.expect(HEADER).bounds, header.bounds);
    // 24 px, at the header's end, 8 px from it, on its bottom edge.
    assert_eq!(new.bounds.height, 24.);
    assert!(close(new.bounds.x + new.bounds.width, 8. + 300. - 16. - 8.));
    assert!(close(new.bounds.y + new.bounds.height, 8. + 64.));
    ui.click(NEW);
    assert_eq!(ui.read(|list, _| list.added), 1);
    assert_eq!(ui.read(|list, _| list.toggles.clone()), Vec::<bool>::new());

    ui.hover(GROUND);
    assert!(!ui.frame().contains(NEW), "hidden once the pointer leaves");
    // A click focuses the header without a ring: no action once the
    // pointer leaves.
    ui.click(HEADER);
    ui.hover(GROUND);
    let tree = ui.frame();
    assert!(tree.expect(HEADER).states.focused);
    assert!(!tree.contains(NEW));
}

#[gpui_kit::test]
fn the_action_shows_on_keyboard_focus_and_tab_reaches_it(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.press("tab");
    assert!(ui.find(HEADER).states.focus_visible);
    assert!(
        ui.frame().contains(NEW),
        "shown while the header has the keyboard"
    );
    ui.press("tab");
    let tree = ui.frame();
    let new = tree.expect(NEW);
    assert!(new.states.focused && new.states.focus_visible);
    ui.press("enter");
    assert_eq!(ui.read(|list, _| list.added), 1);
    ui.press("tab");
    let tree = ui.frame();
    assert!(tree.expect("list.after").states.focused);
    assert!(!tree.contains(NEW), "hidden once the keyboard leaves");
}

#[test]
fn the_action_shows_on_hover_or_keyboard_focus() {
    use group_header::shows_action;
    assert!(!shows_action(false, false, false));
    assert!(shows_action(true, false, false));
    assert!(shows_action(false, true, false));
    assert!(shows_action(false, false, true));
}
