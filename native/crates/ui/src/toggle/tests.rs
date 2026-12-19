//! The switch in a window, driven as a person drives it, and as a screen
//! reader hears it.

use super::Toggle;
use crate::Button;
use crate::motion::{self, Preference, duration, springs};
use crate::testkit::{self, Harness, Options, Paint};
use crate::theme::{ActiveTheme as _, Colors, over};
use crate::tokens::switch::{HEIGHT, INSET, THUMB, WIDTH};
use gpui_kit::{
    AppContext as _, Context, IntoElement, MouseButton, ParentElement as _, Render, Styled as _,
};
use gpui_kit::{TestAppContext, VisualTestContext, Window, div, px};

/// One switch between two buttons, recording the changes it asks for.
struct Setting {
    on: bool,
    disabled: bool,
    show_label: bool,
    changes: Vec<bool>,
}

impl Render for Setting {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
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
                Toggle::new("settings.sound", "Sound", self.on)
                    .disabled(self.disabled)
                    .show_label(self.show_label)
                    .command("settings.sound")
                    .on_change(move |on, _, cx| {
                        this.update(cx, |setting, cx| {
                            setting.on = on;
                            setting.changes.push(on);
                            cx.notify();
                        })
                        .ok();
                    }),
            )
            .child(Button::new("after", "After"))
    }
}

fn mount_with(cx: &TestAppContext, arrange: impl FnOnce(&mut Setting)) -> Harness<Setting> {
    let mut setting = Setting {
        on: false,
        disabled: false,
        show_label: false,
        changes: Vec::new(),
    };
    arrange(&mut setting);
    Harness::mount(cx, Options::new(400., 200.), |_, cx| cx.new(|_| setting))
}

fn mount(cx: &TestAppContext, on: bool) -> Harness<Setting> {
    mount_with(cx, |setting| setting.on = on)
}

const ID: &str = "settings.sound";

fn changes(ui: &mut Harness<Setting>) -> Vec<bool> {
    ui.read(|setting, _| setting.changes.clone())
}

fn colors(ui: &mut Harness<Setting>) -> Colors {
    ui.read(|_, cx| cx.theme().colors)
}

/// The thumb as last painted: the round quad of the thumb's size.
fn thumb(ui: &mut Harness<Setting>) -> Paint {
    ui.paint_within(ID)
        .into_iter()
        .find(|paint| paint.bounds.width == THUMB.as_f32() && paint.fill.is_some())
        .expect("the thumb is painted")
}

/// Where the thumb stands, from 0 (off) to 1 (on).
fn travel(ui: &mut Harness<Setting>) -> f32 {
    let track = ui.find(ID).bounds;
    let start = track.x + INSET.as_f32();
    let course = (WIDTH - THUMB - INSET * 2.).as_f32();
    (thumb(ui).bounds.x - start) / course
}

/// The nodes of the accessibility tree the last frame sent to the platform,
/// as `(role, label, toggled)`.
fn accessible(ui: &mut Harness<Setting>) -> Vec<(String, Option<String>, Option<String>)> {
    let window = ui.window();
    let json = ui
        .cx()
        .update_window(window, |_, window, _| window.debug_a11y_tree_json())
        .expect("the test window is open")
        .expect("accessibility is active");
    let tree: serde_json::Value = serde_json::from_str(&json).unwrap();
    let text = |value: &serde_json::Value| value.as_str().map(str::to_string);
    tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .map(|node| {
            let aria = &node["aria"];
            (
                aria["role"].as_str().unwrap_or_default().to_string(),
                text(&aria["label"]),
                text(&aria["toggled"]),
            )
        })
        .collect()
}

/// Lets a screen reader connect to the window and draws two frames, so the
/// platform receives a complete tree.
fn connect_screen_reader(ui: &mut Harness<Setting>) {
    let window = ui.window();
    VisualTestContext::from_window(window, ui.cx()).simulate_accessibility_activation();
    ui.frame();
    ui.frame();
}

/// D-060: the switch announced only "On" or "Off", never the setting.
#[gpui_kit::test]
fn a_screen_reader_hears_the_setting_a_switch_controls(cx: &mut TestAppContext) {
    let mut ui = mount(cx, true);
    connect_screen_reader(&mut ui);
    let heard = accessible(&mut ui);
    let switches: Vec<_> = heard
        .iter()
        .filter(|(role, _, _)| role == "Switch")
        .cloned()
        .collect();
    assert_eq!(
        switches,
        [(
            "Switch".to_string(),
            Some("Sound".to_string()),
            Some("True".to_string())
        )],
        "the window announced {heard:?}"
    );
    // Flipped, it says so under the same name.
    ui.click(ID);
    ui.frame();
    let heard = accessible(&mut ui);
    assert!(
        heard.contains(&(
            "Switch".to_string(),
            Some("Sound".to_string()),
            Some("False".to_string())
        )),
        "{heard:?}"
    );
}

#[gpui_kit::test]
fn a_click_space_and_enter_flip_the_switch(cx: &mut TestAppContext) {
    let mut ui = mount(cx, false);
    ui.click(ID);
    assert_eq!(changes(&mut ui), [true]);
    let node = ui.find(ID);
    assert!(node.states.checked && node.states.focused && !node.states.focus_visible);
    ui.press("space");
    assert_eq!(changes(&mut ui), [true, false]);
    ui.press("enter");
    assert_eq!(changes(&mut ui), [true, false, true]);
    assert!(
        ui.find(ID).states.focus_visible,
        "the keyboard shows the ring"
    );
}

#[gpui_kit::test]
fn tab_reaches_the_switch_and_shows_its_ring(cx: &mut TestAppContext) {
    let mut ui = mount(cx, false);
    ui.press("tab tab");
    let node = ui.find(ID);
    assert!(node.states.focused && node.states.focus_visible);
    // The ring is drawn outside the track, in the ring's colour.
    ui.advance(duration::FOCUS);
    let track = node.bounds;
    let ring = colors(&mut ui).focus_ring;
    let drawn = ui.paint_within(ID).into_iter().any(|paint| {
        paint.bounds.x < track.x
            && paint.border_widths[0] > 0.
            && testkit::same_color(paint.border_color, ring, 0.01)
    });
    assert!(drawn, "no ring around the track");
}

#[gpui_kit::test]
fn a_disabled_switch_takes_no_input_and_no_tab_stop(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |setting| setting.disabled = true);
    assert!(ui.find(ID).states.disabled);
    ui.hover(ID);
    assert!(!ui.find(ID).states.hovered);
    ui.click(ID);
    assert_eq!(changes(&mut ui), Vec::<bool>::new());
    ui.press("tab tab");
    assert!(ui.find("after").states.focused, "Tab passes it by");
}

#[gpui_kit::test]
fn hover_and_press_deepen_the_off_track(cx: &mut TestAppContext) {
    let mut ui = mount(cx, false);
    let colors = colors(&mut ui);
    let ladder = colors.state;
    // A point of the track the thumb does not cover.
    let track = ui.find(ID).bounds;
    let spot = gpui_kit::point(
        px(track.x + track.width - INSET.as_f32() - 1.),
        px(track.y + 1.),
    );
    let rest = ui.fill_at(spot);
    let expected = over(colors.wash(ladder.track), colors.surface);
    assert!(testkit::same_color(rest, expected, 0.01), "{rest:?}");
    ui.hover(ID);
    ui.advance(duration::HOVER_IN);
    assert!(ui.find(ID).states.hovered);
    let hovered = ui.fill_at(spot);
    let expected = over(colors.wash(ladder.track_hover), colors.surface);
    assert!(testkit::same_color(hovered, expected, 0.01), "{hovered:?}");
    ui.mouse_down(ID, MouseButton::Left);
    assert!(ui.find(ID).states.pressed);
    ui.mouse_up(ID, MouseButton::Left);
    assert_eq!(changes(&mut ui), [true]);
    // On, the track takes the primary colour once its crossfade ends.
    ui.hover(gpui_kit::point(px(390.), px(190.)));
    ui.advance(duration::STATE_COLOR + duration::HOVER_OUT);
    let on = ui.fill_at(gpui_kit::point(
        px(track.x + INSET.as_f32() + 1.),
        px(track.y + 1.),
    ));
    assert!(testkit::same_color(on, colors.primary, 0.01), "{on:?}");
}

#[gpui_kit::test]
fn the_thumb_springs_across_and_turns_back_smoothly(cx: &mut TestAppContext) {
    let mut ui = mount(cx, false);
    let track = ui.find(ID).bounds;
    assert_eq!(
        (track.width, track.height),
        (WIDTH.as_f32(), HEIGHT.as_f32())
    );
    assert_eq!(travel(&mut ui), 0.);
    ui.click(ID);
    ui.frame();
    ui.advance(duration::PILL / 4);
    let early = travel(&mut ui);
    assert!(early > 0. && early < 1., "{early}");
    // The thumb's spring arrives in the pill's 220 ms.
    ui.advance(duration::PILL - duration::PILL / 4);
    let arrived = travel(&mut ui);
    assert!(arrived >= 1. - springs::ARRIVAL - 0.05, "{arrived}");
    ui.advance(duration::PILL);
    assert_eq!(travel(&mut ui), 1.);

    // Flipped back mid-flight, it turns from where it is.
    ui.click(ID);
    ui.frame();
    ui.advance(duration::PILL / 4);
    let turning = travel(&mut ui);
    ui.click(ID);
    ui.frame();
    let after = travel(&mut ui);
    assert!((after - turning).abs() < 0.25, "{after} from {turning}");
}

#[gpui_kit::test]
fn under_reduced_motion_the_thumb_takes_its_place_at_once(cx: &mut TestAppContext) {
    let mut ui = mount(cx, false);
    ui.cx()
        .update(|cx| motion::set_preference(Preference::Reduce, cx));
    ui.click(ID);
    ui.frame();
    assert_eq!(travel(&mut ui), 1.);
}

#[gpui_kit::test]
fn a_switch_can_draw_its_name_which_takes_the_same_press(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |setting| setting.show_label = true);
    let node = ui.find(ID);
    assert_eq!(node.label, "Sound");
    assert!(node.bounds.width > WIDTH.as_f32(), "the name is part of it");
    // A press on the name, past the track, flips it.
    let on_name = gpui_kit::point(
        px(node.bounds.x + node.bounds.width - 2.),
        px(node.bounds.y + node.bounds.height / 2.),
    );
    ui.click(on_name);
    assert_eq!(changes(&mut ui), [true]);
}

#[gpui_kit::test]
fn the_switch_records_its_state_and_command(cx: &mut TestAppContext) {
    let mut ui = mount(cx, true);
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let node = tree.expect(ID);
    assert_eq!(node.role, crate::automation::Role::Switch);
    assert_eq!(node.label, "Sound");
    assert!(node.states.checked);
    assert_eq!(node.command.as_deref(), Some("settings.sound"));
}
