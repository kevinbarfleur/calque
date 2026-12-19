//! The form in a window, driven as a person drives it: sections and their
//! card, every row kind in every state, a setting's label and control as
//! one unit, and what a screen reader hears.

use super::{
    ActionRow, ButtonRow, ChoiceRow, Code, FormSection, FormText, InfoRow, LinkRow, NavRow,
    PageTitle, PlainRow, PreferenceRow, SelectRow, SwitchRow, select_width,
};
use crate::automation::{self, Automation as _, Node, Role, Tree};
use crate::motion::{delay, duration};
use crate::select::SelectOption;
use crate::testkit::{self, Harness, Options, Paint};
use crate::theme::{ActiveTheme as _, Colors, Scheme, over};
use crate::tokens::{form, stroke, switch};
use crate::{Button, ButtonVariant, IconName};
use gpui_kit::{
    AppContext as _, Context, Hsla, IntoElement, MouseButton, ParentElement as _, Render,
    SharedString, Styled as _, TestAppContext, VisualTestContext, WeakEntity, Window, div, point,
    px,
};

/// How a row or a setting is arranged by a test.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Shape {
    #[default]
    Live,
    Disabled,
    Busy,
    Invalid,
}

#[derive(Clone, Default)]
struct Config {
    reconnect: Shape,
    sound: Shape,
    theme: Shape,
    /// The theme has one option only.
    single_theme: bool,
}

/// A settings page with every kind of row, recording what it is asked.
struct Page {
    config: Config,
    sound: bool,
    theme: SharedString,
    mode: SharedString,
    log: Vec<String>,
}

fn record(page: &WeakEntity<Page>, entry: String, cx: &mut gpui_kit::App) {
    page.update(cx, |page, cx| {
        page.log.push(entry);
        cx.notify();
    })
    .ok();
}

impl Page {
    fn general(&self, page: &WeakEntity<Page>) -> FormSection {
        let mut sound = SwitchRow::new("settings.sound", "Sound", self.sound)
            .subtitle("Plays when a turn ends")
            .command("settings.sound")
            .on_change({
                let page = page.clone();
                move |on, _, cx| {
                    page.update(cx, |page, _| page.sound = on).ok();
                    record(&page, format!("sound {on}"), cx);
                }
            });
        sound = match self.config.sound {
            Shape::Live => sound,
            Shape::Disabled => sound.disabled("No sound device"),
            Shape::Busy => sound.busy(true),
            Shape::Invalid => sound.error("Could not save the setting"),
        };
        let mut options = vec![
            SelectOption::new("system", "System").subtitle("Follows Windows"),
            SelectOption::new("light", "Light"),
            SelectOption::new("dark", "Dark"),
        ];
        if self.config.single_theme {
            options.truncate(1);
        }
        let mut theme = SelectRow::new("settings.theme", "Theme", options)
            .selected(self.theme.clone())
            .on_change({
                let page = page.clone();
                move |key, _, cx| record(&page, format!("theme {key}"), cx)
            });
        theme = match self.config.theme {
            Shape::Live => theme,
            Shape::Disabled => theme.disabled("Set by your administrator"),
            Shape::Busy => theme.busy(true),
            Shape::Invalid => theme.error("That theme is gone"),
        };
        let name = PreferenceRow::new(
            "settings.name",
            "Name",
            Button::new("settings.name.edit", "Change"),
        )
        .labels("settings.name.edit");
        FormSection::new("settings.general", "General")
            .titled()
            .footer("Applies at once")
            .row(sound)
            .row(theme)
            .row(name)
    }

    fn server(&self, page: &WeakEntity<Page>) -> FormSection {
        let log = |entry: &'static str| {
            let page = page.clone();
            move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                record(&page, entry.to_string(), cx)
            }
        };
        let mut reconnect = ActionRow::new("settings.reconnect", "Reconnect")
            .command("server.reconnect")
            .on_click(log("reconnect"));
        reconnect = match self.config.reconnect {
            Shape::Disabled => reconnect.disabled("Connect a server first"),
            Shape::Busy => reconnect.busy(true),
            Shape::Live | Shape::Invalid => reconnect,
        };
        FormSection::new("settings.server", "Server")
            .titled()
            .row(
                NavRow::new("settings.models", "Models")
                    .icon(IconName::Cpu)
                    .subtitle("Shown in the picker")
                    .value("12")
                    .on_click(log("models")),
            )
            .row(reconnect)
            .row(
                ActionRow::new("settings.forget", "Forget server")
                    .danger()
                    .on_click(log("forget")),
            )
            .row(InfoRow::new("settings.version", "Version", "2.0.1"))
            .row(
                InfoRow::new("settings.address", "Address", "127.0.0.1:4096")
                    .on_click(log("copy address")),
            )
            .row(LinkRow::new("settings.privacy", "Privacy Policy").on_click(log("privacy")))
            .row(
                ButtonRow::new()
                    .child(Button::new("settings.connect", "Connect").on_click(log("connect")))
                    .child(
                        Button::new("settings.remove", "Remove")
                            .variant(ButtonVariant::Destructive)
                            .on_click(log("remove")),
                    ),
            )
    }

    fn modes(&self, page: &WeakEntity<Page>) -> FormSection {
        let rows =
            [("system", "System"), ("light", "Light"), ("dark", "Dark")].map(|(key, title)| {
                let page = page.clone();
                ChoiceRow::new(format!("settings.mode.{key}"), title, self.mode == key).on_click(
                    move |_, _, cx| {
                        page.update(cx, |page, _| page.mode = key.into()).ok();
                        record(&page, format!("mode {key}"), cx);
                    },
                )
            });
        FormSection::new("settings.mode", "Appearance")
            .titled()
            .rows(rows)
            .row(PlainRow::new().child(FormText::note(
                "settings.mode.note",
                "Applies to every window",
            )))
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = cx.entity().downgrade();
        // An opaque ground, so painted fills compose as the screen shows them.
        div()
            .size_full()
            .bg(cx.theme().colors.surface)
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(div().flex().child(Button::new("before", "Before")))
            .child(PageTitle::new("settings.title", "Settings").icon(IconName::Settings))
            .child(self.general(&page))
            .child(self.server(&page))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(20.))
                    .child(
                        div()
                            .h(px(4.))
                            .automation(Node::new("above", Role::Text, "Above")),
                    )
                    .child(FormSection::new("settings.empty", "Nothing"))
                    .child(
                        div()
                            .h(px(4.))
                            .automation(Node::new("below", Role::Text, "Below")),
                    ),
            )
            .child(FormSection::new("settings.later", "Later").titled())
            .child(self.modes(&page))
            .child(FormText::prose(
                "settings.prose",
                "Settings apply to this machine.",
            ))
            .child(FormText::error(
                "settings.failure",
                "The server refused the change.",
            ))
            .child(Code::new("settings.code", "opencode serve --port 4096"))
            .child(div().flex().child(Button::new("after", "After")))
    }
}

fn mount_with(cx: &TestAppContext, arrange: impl FnOnce(&mut Config)) -> Harness<Page> {
    mount_in(cx, Scheme::Dark, arrange)
}

fn mount_in(
    cx: &TestAppContext,
    scheme: Scheme,
    arrange: impl FnOnce(&mut Config),
) -> Harness<Page> {
    let mut config = Config::default();
    arrange(&mut config);
    let page = Page {
        config,
        sound: false,
        theme: "system".into(),
        mode: "system".into(),
        log: Vec::new(),
    };
    Harness::mount(cx, Options::new(800., 1500.).scheme(scheme), |_, cx| {
        cx.new(|_| page)
    })
}

fn mount(cx: &TestAppContext) -> Harness<Page> {
    mount_with(cx, |_| {})
}

fn log(ui: &mut Harness<Page>) -> Vec<String> {
    ui.read(|page, _| page.log.clone())
}

fn colors(ui: &mut Harness<Page>) -> Colors {
    ui.read(|_, cx| cx.theme().colors)
}

/// The card's own colour where nothing lies on it.
fn card(colors: &Colors) -> Hsla {
    over(colors.wash(colors.state.plate), colors.surface)
}

/// A point inside a row's leading padding, where only fills are painted.
fn padding_of(ui: &mut Harness<Page>, id: &str) -> gpui_kit::Point<gpui_kit::Pixels> {
    let row = ui.find(id).bounds;
    point(
        px(row.x + form::ROW_PADDING_X.as_f32() / 2.),
        px(row.y + row.height / 2.),
    )
}

/// Presses Tab until `id` holds the keyboard.
#[track_caller]
fn tab_to(ui: &mut Harness<Page>, id: &str) {
    for _ in 0..40 {
        ui.press("tab");
        if ui.find(id).states.focused {
            return;
        }
    }
    panic!("Tab never reached `{id}`");
}

/// Lets a menu finish arriving or leaving.
fn settle(ui: &mut Harness<Page>) -> Tree {
    ui.frame();
    ui.advance(duration::MENU);
    ui.frame()
}

/// The quads of the last frame of the size given, with a fill.
fn quads_of(ui: &mut Harness<Page>, width: f32, height: f32) -> Vec<Paint> {
    ui.paint()
        .into_iter()
        .filter(|paint| {
            (paint.bounds.width - width).abs() < 0.01
                && (paint.bounds.height - height).abs() < 0.01
                && paint.fill.is_some_and(|fill| fill.a > 0.)
        })
        .collect()
}

/// What the platform's accessibility layer hears, as `(role, label)`.
fn heard(ui: &mut Harness<Page>) -> Vec<(String, String)> {
    let window = ui.window();
    VisualTestContext::from_window(window, ui.cx()).simulate_accessibility_activation();
    ui.frame();
    ui.frame();
    let json = ui
        .cx()
        .update_window(window, |_, window, _| window.debug_a11y_tree_json())
        .expect("the test window is open")
        .expect("accessibility is active");
    let tree: serde_json::Value = serde_json::from_str(&json).unwrap();
    tree["nodes"]
        .as_object()
        .unwrap()
        .values()
        .map(|node| {
            let aria = &node["aria"];
            (
                aria["role"].as_str().unwrap_or_default().to_string(),
                aria["label"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

#[gpui_kit::test]
fn a_section_draws_its_title_card_and_footer_with_inset_hairlines(cx: &mut TestAppContext) {
    for scheme in [Scheme::Dark, Scheme::Light] {
        let mut ui = mount_in(cx, scheme, |_| {});
        let colors = colors(&mut ui);
        let tree = ui.frame();
        tree.assert_no_conflicts();
        assert_eq!(tree.unlabeled().count(), 0);
        let section = tree.expect("settings.server");
        assert_eq!((section.role, &*section.label), (Role::List, "Server"));
        let title = tree.expect("settings.server.title");
        assert_eq!((title.role, &*title.label), (Role::Heading, "Server"));
        assert_eq!(title.bounds.height, form::TITLE.1.as_f32());
        let footer = tree.expect("settings.general.footer");
        assert_eq!(
            (footer.role, &*footer.label),
            (Role::Text, "Applies at once")
        );

        // The card: the section's width, radius 10, the plate over the ground.
        let first = tree.expect("settings.models").bounds;
        let last = tree.expect("settings.remove").bounds;
        let card_quad = ui
            .paint()
            .into_iter()
            .find(|paint| {
                paint.bounds.x == section.bounds.x
                    && paint.bounds.y == first.y
                    && paint.corner_radii == [form::RADIUS.as_f32(); 4]
                    && paint.fill.is_some()
            })
            .expect("the card is painted");
        assert_eq!(card_quad.bounds.width, section.bounds.width);
        assert!(card_quad.bounds.y + card_quad.bounds.height >= last.y + last.height);
        let spot = padding_of(&mut ui, "settings.reconnect");
        let at = ui.fill_at(spot);
        assert!(
            testkit::same_color(at, card(&colors), 0.01),
            "{scheme:?}: {at:?}"
        );

        // A hairline between rows, from 12 px in to the card's end.
        let hairlines: Vec<Paint> = ui
            .paint()
            .into_iter()
            .filter(|paint| {
                paint.bounds.height == stroke::HAIRLINE.as_f32()
                    && paint.bounds.x == section.bounds.x + form::SEPARATOR_INSET.as_f32()
            })
            .collect();
        // Seven rows in the server card: six hairlines; three plus one in the
        // others; none above a card's first row.
        assert_eq!(hairlines.len(), 6 + 2 + 3, "{scheme:?}");
        for hairline in &hairlines {
            assert!(
                (hairline.bounds.x + hairline.bounds.width
                    - section.bounds.x
                    - section.bounds.width)
                    .abs()
                    < 0.01
            );
            let fill = hairline.fill.expect("a hairline is a fill");
            assert!(
                testkit::same_color(fill, colors.hairline(), 0.01),
                "{fill:?}"
            );
        }

        // Every row keeps its least height.
        for id in [
            "settings.sound.label",
            "settings.theme.label",
            "settings.models",
            "settings.reconnect",
            "settings.version",
            "settings.privacy",
            "settings.mode.dark",
        ] {
            assert!(
                tree.expect(id).bounds.height >= form::ROW_HEIGHT.as_f32(),
                "{id} is lower than a row"
            );
        }
    }
}

#[gpui_kit::test]
fn an_empty_section_takes_no_room_and_a_title_alone_draws_no_card(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    assert!(!tree.contains("settings.empty"));
    let above = tree.expect("above").bounds;
    let below = tree.expect("below").bounds;
    // One gap of the column between the markers, not two.
    assert_eq!(below.y - (above.y + above.height), 20.);
    let later = tree.expect("settings.later");
    assert!(tree.contains("settings.later.title"));
    assert_eq!(
        later.bounds.height,
        form::TITLE.1.as_f32(),
        "the title alone"
    );
}

#[gpui_kit::test]
fn a_row_answers_the_pointer_with_timed_fills_rounded_at_the_card_corners(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let colors = colors(&mut ui);
    let ladder = colors.state;
    let lit = |alpha: f32| over(colors.wash(alpha), card(&colors));
    let spot = padding_of(&mut ui, "settings.reconnect");
    ui.hover("settings.reconnect");
    ui.advance(duration::HOVER_IN);
    assert!(ui.find("settings.reconnect").states.hovered);
    let hovered = ui.fill_at(spot);
    assert!(
        testkit::same_color(hovered, lit(ladder.hover), 0.01),
        "{hovered:?}"
    );
    ui.mouse_down("settings.reconnect", MouseButton::Left);
    assert!(ui.find("settings.reconnect").states.pressed);
    let pressed = ui.fill_at(spot);
    assert!(
        testkit::same_color(pressed, lit(ladder.pressed), 0.01),
        "{pressed:?}"
    );
    ui.mouse_up("settings.reconnect", MouseButton::Left);
    assert_eq!(log(&mut ui), ["reconnect"]);
    let node = ui.find("settings.reconnect");
    assert_eq!((node.role, &*node.label), (Role::Button, "Reconnect"));
    assert_eq!(node.command.as_deref(), Some("server.reconnect"));

    // The first row's fill takes the card's top corners only, and leaves.
    ui.hover("settings.models");
    ui.advance(duration::HOVER_IN);
    let models = ui.find("settings.models").bounds;
    // A rounded quad is painted as its pieces, each clipped to its part.
    let corner = form::RADIUS.as_f32();
    let rounded = ui.paint().into_iter().any(|paint| {
        paint.bounds == models
            && paint.fill.is_some_and(|fill| fill.a > 0.)
            && paint.corner_radii == [corner, corner, 0., 0.]
    });
    assert!(rounded, "the first row's fill takes the card's top corners");
    ui.hover(point(px(790.), px(5.)));
    ui.advance(duration::HOVER_OUT);
    let spot = padding_of(&mut ui, "settings.models");
    let rest = ui.fill_at(spot);
    assert!(testkit::same_color(rest, card(&colors), 0.01), "{rest:?}");
}

#[gpui_kit::test]
fn the_keyboard_reaches_a_row_runs_it_and_rings_it_inside(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    tab_to(&mut ui, "settings.reconnect");
    let node = ui.find("settings.reconnect");
    assert!(node.states.focus_visible);
    ui.advance(duration::FOCUS);
    let ring = colors(&mut ui).focus_ring;
    let row = node.bounds;
    let inside = ui.paint().into_iter().any(|paint| {
        paint.border_widths[0] > 0.
            && testkit::same_color(paint.border_color, ring, 0.01)
            && paint.bounds.x >= row.x
            && paint.bounds.y >= row.y
            && paint.bounds.x + paint.bounds.width <= row.x + row.width + 0.01
            && paint.bounds.y + paint.bounds.height <= row.y + row.height + 0.01
    });
    assert!(inside, "no ring inside the row");
    ui.press("enter");
    ui.press("space");
    assert_eq!(log(&mut ui), ["reconnect", "reconnect"]);
    // A pointer press leaves no ring behind.
    ui.click("settings.forget");
    let forget = ui.find("settings.forget");
    assert!(forget.states.focused && !forget.states.focus_visible);
}

#[gpui_kit::test]
fn a_disabled_row_says_why_and_takes_no_input_nor_tab_stop(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |config| config.reconnect = Shape::Disabled);
    let node = ui.find("settings.reconnect");
    assert!(node.states.disabled);
    assert_eq!(node.description.as_deref(), Some("Connect a server first"));
    ui.hover("settings.reconnect");
    assert!(!ui.find("settings.reconnect").states.hovered);
    ui.click("settings.reconnect");
    assert!(log(&mut ui).is_empty());
    tab_to(&mut ui, "settings.models");
    ui.press("tab");
    assert!(
        ui.find("settings.forget").states.focused,
        "Tab passes it by"
    );
}

#[gpui_kit::test]
fn a_busy_row_rests_keeps_its_tab_stop_and_shows_a_loader(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |config| config.reconnect = Shape::Busy);
    let node = ui.find("settings.reconnect");
    assert!(node.states.busy && !node.states.disabled);
    ui.hover("settings.reconnect");
    assert!(!ui.find("settings.reconnect").states.hovered);
    ui.click("settings.reconnect");
    assert!(log(&mut ui).is_empty());
    tab_to(&mut ui, "settings.reconnect");
    ui.press("enter");
    assert!(log(&mut ui).is_empty());
    assert!(!ui.frame().contains("settings.reconnect.loader"));
    ui.advance(delay::LOADER);
    ui.advance(duration::LOADER_FADE);
    assert!(ui.frame().contains("settings.reconnect.loader"));
}

#[gpui_kit::test]
fn each_row_kind_names_itself_and_the_platform_hears_it(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    let models = tree.expect("settings.models");
    assert_eq!((models.role, &*models.label), (Role::Row, "Models"));
    assert_eq!(models.description.as_deref(), Some("Shown in the picker"));
    assert_eq!(models.value.as_deref(), Some("12"));
    let forget = tree.expect("settings.forget");
    assert_eq!(
        (forget.role, &*forget.label),
        (Role::Button, "Forget server")
    );
    let version = tree.expect("settings.version");
    assert_eq!(
        (version.role, version.value.as_deref()),
        (Role::Text, Some("2.0.1"))
    );
    let address = tree.expect("settings.address");
    assert_eq!(address.role, Role::Row);
    assert_eq!(tree.expect("settings.privacy").role, Role::Link);
    let modes: Vec<(&str, bool)> = ["system", "light", "dark"]
        .map(|key| {
            let node = tree.expect(&format!("settings.mode.{key}"));
            (node.label.as_ref(), node.states.selected)
        })
        .to_vec();
    assert_eq!(modes, [("System", true), ("Light", false), ("Dark", false)]);
    let note = tree.expect("settings.mode.note");
    assert_eq!(
        (note.role, note.value.as_deref()),
        (Role::Status, Some("muted"))
    );

    // A read-only pair takes no keyboard; the pressable one runs.
    let window = ui.window();
    let focusable = |ui: &mut Harness<Page>, id: &str| {
        ui.cx()
            .update_window(window, |_, window, _| {
                automation::focus_handle(window, id).is_some()
            })
            .unwrap()
    };
    assert!(!focusable(&mut ui, "settings.version"));
    assert!(focusable(&mut ui, "settings.address"));
    ui.click("settings.address");
    ui.click("settings.privacy");
    ui.click("settings.mode.dark");
    assert_eq!(log(&mut ui), ["copy address", "privacy", "mode dark"]);
    assert!(ui.find("settings.mode.dark").states.selected);
    assert!(!ui.find("settings.mode.system").states.selected);

    let heard = heard(&mut ui);
    // Rows reach the platform as buttons, as a list row does.
    for expected in [
        ("Button", "Models. Shown in the picker. 12"),
        ("Button", "Address: 127.0.0.1:4096"),
        ("Link", "Privacy Policy"),
        ("Button", "Forget server"),
        ("Switch", "Sound"),
        ("ComboBox", "Theme"),
    ] {
        let expected = (expected.0.to_string(), expected.1.to_string());
        assert!(heard.contains(&expected), "{expected:?} not in {heard:?}");
    }
}

#[gpui_kit::test]
fn pressing_a_switch_label_flips_the_switch_and_gives_it_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    let switch_node = tree.expect("settings.sound");
    assert_eq!(
        (switch_node.role, &*switch_node.label),
        (Role::Switch, "Sound")
    );
    assert!(!switch_node.states.checked);
    assert_eq!(switch_node.command.as_deref(), Some("settings.sound"));
    let label = tree.expect("settings.sound.label");
    assert_eq!((label.role, &*label.label), (Role::Text, "Sound"));
    assert_eq!(label.description.as_deref(), Some("Plays when a turn ends"));

    ui.click("settings.sound.label");
    assert_eq!(log(&mut ui), ["sound true"]);
    let node = ui.find("settings.sound");
    assert!(node.states.checked && node.states.focused);
    // The label side reaches to the row's own edge, padding included.
    let label = ui.find("settings.sound.label").bounds;
    ui.click(point(px(label.x + 2.), px(label.y + 2.)));
    assert_eq!(log(&mut ui), ["sound true", "sound false"]);
    // The switch itself flips once per press: the label does not hear it.
    ui.click("settings.sound");
    assert_eq!(log(&mut ui), ["sound true", "sound false", "sound true"]);
    ui.press("space");
    assert_eq!(log(&mut ui).last().map(String::as_str), Some("sound false"));
}

#[gpui_kit::test]
fn the_pointer_over_a_switch_label_lights_the_switch(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let colors = colors(&mut ui);
    let track = ui.find("settings.sound").bounds;
    // A point of the off track the thumb does not cover.
    let spot = point(
        px(track.x + track.width - switch::INSET.as_f32() - 1.),
        px(track.y + 1.),
    );
    let rest = ui.fill_at(spot);
    let expected = over(colors.wash(colors.state.track), card(&colors));
    assert!(testkit::same_color(rest, expected, 0.01), "{rest:?}");
    ui.hover("settings.sound.label");
    ui.advance(duration::HOVER_IN);
    assert!(ui.find("settings.sound").states.hovered, "one control");
    let lit = ui.fill_at(spot);
    let expected = over(colors.wash(colors.state.track_hover), card(&colors));
    assert!(testkit::same_color(lit, expected, 0.01), "{lit:?}");
}

#[gpui_kit::test]
fn a_disabled_busy_or_invalid_switch_row_says_so_on_its_label(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |config| config.sound = Shape::Disabled);
    let label = ui.find("settings.sound.label");
    assert!(label.states.disabled);
    assert_eq!(label.description.as_deref(), Some("No sound device"));
    assert!(ui.find("settings.sound").states.disabled);
    ui.click("settings.sound.label");
    ui.click("settings.sound");
    assert!(log(&mut ui).is_empty());

    let mut ui = mount_with(cx, |config| config.sound = Shape::Busy);
    assert!(ui.find("settings.sound.label").states.busy);
    ui.click("settings.sound.label");
    ui.click("settings.sound");
    assert!(log(&mut ui).is_empty(), "a pending write takes no change");
    ui.advance(delay::LOADER);
    ui.advance(duration::LOADER_FADE);
    assert!(ui.frame().contains("settings.sound.loader"));

    let mut ui = mount_with(cx, |config| config.sound = Shape::Invalid);
    let label = ui.find("settings.sound.label");
    assert!(label.states.invalid);
    assert_eq!(
        label.description.as_deref(),
        Some("Could not save the setting")
    );
    ui.click("settings.sound.label");
    assert_eq!(log(&mut ui), ["sound true"], "it can be set again");
}

#[gpui_kit::test]
fn a_select_row_names_the_setting_carries_its_value_and_sizes_its_trigger(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    let theme = tree.expect("settings.theme");
    assert_eq!((theme.role, &*theme.label), (Role::Select, "Theme"));
    assert_eq!(theme.value.as_deref(), Some("System"));
    // The chosen option's subtitle under the label (SET-20).
    let label = tree.expect("settings.theme.label");
    assert_eq!(label.description.as_deref(), Some("Follows Windows"));
    // Six characters at most: the least width.
    assert_eq!(theme.bounds.width, select_width(6).as_f32());
    assert_eq!(theme.bounds.width, form::SELECT_MIN.as_f32());
    // The trigger ends at the row's padding.
    let section = tree.expect("settings.general").bounds;
    assert_eq!(
        theme.bounds.x + theme.bounds.width,
        section.x + section.width - form::ROW_PADDING_X.as_f32()
    );
}

#[gpui_kit::test]
fn pressing_a_select_label_opens_the_menu_from_the_trigger(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click("settings.theme.label");
    let tree = settle(&mut ui);
    // Open, the keyboard is in the menu, as when the trigger opens it.
    assert!(tree.expect("settings.theme").states.expanded);
    assert!(tree.contains("settings.theme.menu"));
    ui.click("settings.theme.menu.item.dark");
    assert_eq!(log(&mut ui), ["theme dark"]);
    let tree = settle(&mut ui);
    assert!(!tree.contains("settings.theme.menu"));
    assert!(tree.expect("settings.theme").states.focused);
}

#[gpui_kit::test]
fn a_select_row_with_nothing_to_choose_reads_as_text_and_its_label_opens_nothing(
    cx: &mut TestAppContext,
) {
    for (name, arrange) in [
        (
            "one option",
            (|config: &mut Config| config.single_theme = true) as fn(&mut Config),
        ),
        ("disabled", |config: &mut Config| {
            config.theme = Shape::Disabled
        }),
        ("busy", |config: &mut Config| config.theme = Shape::Busy),
    ] {
        let mut ui = mount_with(cx, arrange);
        let tree = ui.frame();
        let theme = tree.expect("settings.theme");
        assert_eq!(theme.role, Role::Select, "{name}");
        assert_eq!(theme.value.as_deref(), Some("System"), "{name}");
        let label = tree.expect("settings.theme.label");
        match name {
            "disabled" => {
                assert!(theme.states.disabled && label.states.disabled);
                assert_eq!(
                    label.description.as_deref(),
                    Some("Set by your administrator")
                );
            }
            "busy" => assert!(theme.states.busy && label.states.busy),
            _ => assert!(theme.states.disabled, "{name}"),
        }
        ui.click("settings.theme.label");
        let tree = settle(&mut ui);
        assert!(!tree.contains("settings.theme.menu"), "{name}");
    }
}

#[gpui_kit::test]
fn an_invalid_select_row_shows_its_error_and_a_lost_value_falls_back(cx: &mut TestAppContext) {
    let mut ui = mount_with(cx, |config| config.theme = Shape::Invalid);
    ui.update(|page, _, cx| {
        page.theme = "sepia".into();
        cx.notify();
    });
    let tree = ui.frame();
    let label = tree.expect("settings.theme.label");
    assert!(label.states.invalid);
    assert_eq!(label.description.as_deref(), Some("That theme is gone"));
    assert_eq!(
        tree.expect("settings.theme").value.as_deref(),
        Some("System")
    );
}

#[gpui_kit::test]
fn a_preference_label_gives_its_control_the_keyboard(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.click("settings.name.label");
    assert!(ui.find("settings.name.edit").states.focused);
    assert!(log(&mut ui).is_empty(), "focus only");
}

#[gpui_kit::test]
fn a_button_row_ends_the_row_with_its_buttons_eight_apart(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    let section = tree.expect("settings.server").bounds;
    let connect = tree.expect("settings.connect").bounds;
    let remove = tree.expect("settings.remove").bounds;
    assert_eq!(
        remove.x + remove.width,
        section.x + section.width - form::ROW_PADDING_X.as_f32()
    );
    assert_eq!(
        remove.x - (connect.x + connect.width),
        form::BUTTON_GAP.as_f32()
    );
    ui.click("settings.remove");
    assert_eq!(log(&mut ui), ["remove"]);
}

#[gpui_kit::test]
fn tiles_carry_their_glyph_on_the_plate_at_their_two_sizes(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let colors = colors(&mut ui);
    for (side, owner) in [
        (form::TILE, "settings.models"),
        (form::HEADER_TILE, "settings.title"),
    ] {
        let area = ui.find(owner).bounds;
        let side = side.as_f32();
        let pieces: Vec<Paint> = quads_of(&mut ui, side, side)
            .into_iter()
            .filter(|paint| paint.bounds.y >= area.y && paint.bounds.y < area.y + area.height)
            .collect();
        assert!(
            pieces
                .iter()
                .any(|paint| paint.corner_radii == [form::TILE_RADIUS.as_f32(); 4]),
            "no rounded {side} px tile in {owner}"
        );
        for piece in &pieces {
            let fill = piece.fill.unwrap();
            assert!(testkit::same_color(
                fill,
                colors.wash(colors.state.plate),
                0.01
            ));
        }
    }
    let title = ui.find("settings.title");
    assert_eq!((title.role, &*title.label), (Role::Heading, "Settings"));
    assert_eq!(
        title.bounds.height,
        form::PAGE_TITLE.1.as_f32().max(form::HEADER_TILE.as_f32())
    );
}

#[gpui_kit::test]
fn page_text_says_its_state_and_code_can_be_selected(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    let prose = tree.expect("settings.prose");
    assert_eq!((prose.role, prose.value.as_deref()), (Role::Text, None));
    let failure = tree.expect("settings.failure");
    assert_eq!(
        (failure.role, failure.value.as_deref()),
        (Role::Status, Some("danger"))
    );
    let code = tree.expect("settings.code");
    assert_eq!(
        (code.role, &*code.label),
        (Role::Text, "opencode serve --port 4096")
    );
    assert_eq!(code.bounds.height, form::CODE.1.as_f32());

    // A drag across the line selects it, and the copy keys copy it from
    // wherever the keyboard is in the window.
    ui.click("before");
    let bounds = code.bounds;
    let middle = bounds.y + bounds.height / 2.;
    ui.drag(
        point(px(bounds.x + 1.), px(middle)),
        point(px(bounds.x + bounds.width - 1.), px(middle)),
    );
    ui.mouse_up(
        point(px(bounds.x + bounds.width - 1.), px(middle)),
        MouseButton::Left,
    );
    let window = ui.window();
    let selected = ui
        .cx()
        .update_window(window, |_, window, cx| {
            gpui_kit::base::TextSelection::selected_text(window, cx).to_string()
        })
        .unwrap();
    assert_eq!(selected, "opencode serve --port 4096");
    ui.press("ctrl-c");
    let copied = ui.cx().read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("opencode serve --port 4096"));
}
