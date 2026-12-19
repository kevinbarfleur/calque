//! The scheme: the person's choice, the system's, and the switch between
//! them, driven at run time the way the application drives it.

use super::*;
use crate::commands::Refusal;
use crate::remote::{Bridge, install_events};
use crate::store::{Checked, Declared as _, UiState};
use crate::testing::{mount_shell, run};
use control::Handler as _;
use control::api::{Scheme as WireScheme, SchemeParams};
use gpui_kit::component::input::InputState;
use gpui_kit::component::text::TextView;
use gpui_kit::{
    AppContext as _, Context, Entity, Hsla, IntoElement, ParentElement as _, Render, Rgba,
    Styled as _, TestAppContext, Window, div, point, px,
};
use std::time::Duration;
use ui::automation::{Automation as _, Node, Role};
use ui::motion::{Preference as Motion, set_preference as set_motion};
use ui::testkit::{self, Harness, Options, same_color};
use ui::{TextField, Theme};

const FIELD: &str = "probe.field";
const REPLY: &str = "probe.reply";

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn colors_of(scheme: Scheme) -> Colors {
    Theme::new(scheme).colors
}

// The choice and its resolution.

#[test]
fn a_choice_resolves_against_the_system() {
    for system in [Scheme::Dark, Scheme::Light] {
        assert_eq!(resolve(Preference::System, system), system);
        assert_eq!(resolve(Preference::Light, system), Scheme::Light);
        assert_eq!(resolve(Preference::Dark, system), Scheme::Dark);
    }
    assert_eq!(scheme_of(WindowAppearance::Dark), Scheme::Dark);
    assert_eq!(scheme_of(WindowAppearance::VibrantDark), Scheme::Dark);
    assert_eq!(scheme_of(WindowAppearance::Light), Scheme::Light);
    assert_eq!(scheme_of(WindowAppearance::VibrantLight), Scheme::Light);
    for preference in Preference::ALL {
        assert_eq!(Preference::parse(preference.key()), Some(preference));
    }
    assert_eq!(Preference::parse(" Light "), Some(Preference::Light));
    assert_eq!(Preference::parse("sepia"), None);
    assert_eq!(Preference::of(Scheme::Dark), Preference::Dark);
    assert_eq!(Preference::of(Scheme::Light), Preference::Light);
}

/// SKN-02: stored as `system`, `light` or `dark`, default System, and an
/// unknown value reads as the default.
#[test]
fn the_stored_choice_reads_back_or_falls_back_to_system() {
    assert_eq!(PREFERENCE.name, "appearance");
    assert_eq!(PREFERENCE.read(None), Preference::System);
    for preference in Preference::ALL {
        let stored = serde_json::to_value(preference).unwrap();
        assert_eq!(stored, json!(preference.key()));
        assert_eq!(PREFERENCE.read(Some(&stored)), preference);
        assert_eq!(PREFERENCE.check(&stored), Checked::Sound);
    }
    for unknown in [json!("sepia"), json!("Light"), json!(1), json!(null)] {
        assert_eq!(PREFERENCE.read(Some(&unknown)), Preference::System);
        assert_eq!(PREFERENCE.check(&unknown), Checked::Refused, "{unknown}");
    }
    assert!(
        crate::state::KEYS
            .iter()
            .any(|key| key.name() == PREFERENCE.name),
        "the store checks the key when it reads its file"
    );
}

/// Prepares the toolkit, a store holding `stored`, and installs the
/// appearance as the launch does. The test platform's system is light.
fn launch(cx: &mut TestAppContext, stored: Option<Preference>) {
    testkit::init(cx, Scheme::Dark);
    cx.update(|cx| {
        store::install(UiState::default(), cx);
        if let Some(preference) = stored {
            store::set(&PREFERENCE, preference, cx);
        }
        install(cx);
    });
}

fn toolkit_dark(cx: &App) -> bool {
    Toolkit::global(cx).is_dark()
}

#[gpui_kit::test]
fn the_launch_shows_the_stored_choice_or_the_system(cx: &mut TestAppContext) {
    for (stored, shown) in [
        (None, Scheme::Light),
        (Some(Preference::System), Scheme::Light),
        (Some(Preference::Dark), Scheme::Dark),
        (Some(Preference::Light), Scheme::Light),
    ] {
        launch(cx, stored);
        cx.update(|cx| {
            assert_eq!(cx.theme().scheme, shown, "{stored:?}");
            assert_eq!(cx.theme().colors, colors_of(shown));
            assert_eq!(toolkit_dark(cx), shown == Scheme::Dark);
            assert_eq!(
                Toolkit::global(cx).tokens.background.color.a,
                0.,
                "the window root stays clear"
            );
            assert_eq!(control_state(cx)["scheme_fading"], json!(false));
        });
    }
}

#[gpui_kit::test]
fn the_system_is_followed_while_the_choice_is_system(cx: &mut TestAppContext) {
    launch(cx, None);
    let shown = |cx: &mut TestAppContext| cx.update(|cx| (cx.theme().scheme, cx.theme().colors));
    cx.update(|cx| system_changed(Scheme::Dark, cx));
    cx.executor().advance_clock(ms(300));
    cx.run_until_parked();
    assert_eq!(shown(cx), (Scheme::Dark, colors_of(Scheme::Dark)));
    cx.update(|cx| {
        assert_eq!(control_state(cx)["system_scheme"], json!("dark"));
        assert_eq!(control_state(cx)["appearance"], json!("system"));
    });

    // A choice of its own holds against the system.
    cx.update(|cx| choose(Preference::Light, cx));
    cx.executor().advance_clock(ms(300));
    cx.run_until_parked();
    cx.update(|cx| {
        system_changed(Scheme::Light, cx);
        system_changed(Scheme::Dark, cx);
    });
    cx.run_until_parked();
    assert_eq!(shown(cx), (Scheme::Light, colors_of(Scheme::Light)));

    // Back to System: the system's last word, dark.
    cx.update(|cx| choose(Preference::System, cx));
    cx.executor().advance_clock(ms(300));
    cx.run_until_parked();
    assert_eq!(shown(cx), (Scheme::Dark, colors_of(Scheme::Dark)));
    cx.update(|cx| assert_eq!(store::get(&PREFERENCE, cx), Preference::System));
}

/// A field and a reply with a code block, on the chat's ground: the
/// toolkit's input and its Markdown beside our own surfaces.
struct Probe {
    input: Entity<InputState>,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(24.))
            .bg(cx.theme().colors.surface)
            .child(
                div()
                    .w(px(320.))
                    .child(TextField::new(FIELD, "Title", &self.input)),
            )
            .child(
                div()
                    .w(px(320.))
                    .child(TextView::markdown("reply", "```\nlet answer = 42;\n```"))
                    .automation(Node::new(REPLY, Role::Region, "Reply")),
            )
    }
}

fn mount_probe(cx: &mut TestAppContext, scheme: Scheme) -> Harness<Probe> {
    Harness::mount(cx, Options::new(480., 320.).scheme(scheme), |window, cx| {
        let input = cx.new(|cx| InputState::new(window, cx).default_value("hello world"));
        cx.new(|_| Probe { input })
    })
}

/// What the toolkit's input paints with. It copies these from the toolkit's
/// theme into its state on every render (`gpui-component`, `input.rs`), so
/// they are what the caret, the selection and the glyphs are drawn in.
#[derive(Debug, PartialEq)]
struct InputInks {
    dark: bool,
    caret: Rgba,
    selection: Rgba,
    foreground: Rgba,
    muted: Rgba,
}

fn input_inks(cx: &App) -> InputInks {
    let theme = Toolkit::global(cx);
    InputInks {
        dark: theme.is_dark(),
        caret: theme.caret.into(),
        selection: theme.selection.into(),
        foreground: theme.foreground.into(),
        muted: theme.muted_foreground.into(),
    }
}

fn inks_of(scheme: Scheme, colors: &Colors) -> InputInks {
    InputInks {
        dark: scheme == Scheme::Dark,
        caret: colors.text.into(),
        selection: colors.wash(colors.state.plate_pressed).into(),
        foreground: colors.text.into(),
        muted: colors.text_secondary.into(),
    }
}

/// What the code block paints inside its padding.
fn code_plate(ui: &mut Harness<Probe>) -> Rgba {
    let bounds = ui.find(REPLY).bounds;
    ui.fill_at(point(px(bounds.x + 8.), px(bounds.y + 8.)))
}

fn plate_of(colors: &Colors) -> Rgba {
    ui::theme::over(colors.stage.code_plate, colors.surface).into()
}

/// D-059, reproduced first: a scheme switched while the window shows a
/// field and a reply must reach the toolkit's input (caret, selection,
/// glyphs) and its Markdown, not only the design system's own surfaces.
/// Before the fix, `ui::Theme::set` installed our colours alone and the
/// input kept the dark inks. The switch goes through the design system's
/// one entry point, as every caller's does.
#[gpui_kit::test]
fn a_run_time_switch_reaches_the_toolkit_input_and_markdown(cx: &mut TestAppContext) {
    testkit::init(cx, Scheme::Dark);
    cx.update(|cx| apply(Scheme::Dark, cx));
    let mut ui = mount_probe(cx, Scheme::Dark);
    ui.click(FIELD);
    ui.press("ctrl-a");
    let dark = colors_of(Scheme::Dark);
    assert_eq!(
        ui.read(|_, cx| input_inks(cx)),
        inks_of(Scheme::Dark, &dark)
    );
    assert!(same_color(code_plate(&mut ui), plate_of(&dark), 0.01));

    for scheme in [Scheme::Light, Scheme::Dark] {
        ui.update(|_, _, cx| Theme::set(scheme, cx));
        let colors = colors_of(scheme);
        assert_eq!(ui.read(|_, cx| cx.theme().colors), colors);
        assert_eq!(
            ui.read(|_, cx| input_inks(cx)),
            inks_of(scheme, &colors),
            "{scheme:?}: the input's inks follow the switch"
        );
        let plate = code_plate(&mut ui);
        assert!(
            same_color(plate, plate_of(&colors), 0.01),
            "{scheme:?}: the code block paints {plate:?}"
        );
    }
}

/// Every scheme reaches the Markdown's code plate.
#[gpui_kit::test]
fn markdown_code_sits_on_the_stage_plate_in_both_schemes(cx: &mut TestAppContext) {
    for scheme in [Scheme::Dark, Scheme::Light] {
        testkit::init(cx, scheme);
        cx.update(|cx| apply(scheme, cx));
        let mut ui = mount_probe(cx, scheme);
        let painted = code_plate(&mut ui);
        assert!(
            same_color(painted, plate_of(&colors_of(scheme)), 0.01),
            "{scheme:?}: the code block paints {painted:?}"
        );
    }
}

fn luminance_of(color: Hsla) -> f32 {
    let rgba = Rgba::from(color);
    rgba.r + rgba.g + rgba.b
}

/// README default 47 (C9): a 240 ms crossfade of every colour, the
/// toolkit's inks included, landing exactly on the new scheme.
#[gpui_kit::test]
fn a_switch_crossfades_every_colour_over_240_ms(cx: &mut TestAppContext) {
    launch(cx, Some(Preference::Dark));
    let mut ui = mount_probe(cx, Scheme::Dark);
    let (dark, light) = (colors_of(Scheme::Dark), colors_of(Scheme::Light));
    ui.update(|_, _, cx| choose(Preference::Light, cx));
    // The first frame: the new scheme, still in the old colours.
    ui.read(|_, cx| {
        assert_eq!(cx.theme().scheme, Scheme::Light);
        assert_eq!(cx.theme().colors, dark);
        assert_eq!(control_state(cx)["scheme"], json!("light"));
        assert_eq!(control_state(cx)["scheme_fading"], json!(true));
        assert_eq!(store::get(&PREFERENCE, cx), Preference::Light);
    });

    ui.advance(ms(120));
    let (scheme, middle) = ui.read(|_, cx| (cx.theme().scheme, cx.theme().colors));
    assert_eq!(scheme, Scheme::Light);
    let (from, to, now) = (
        luminance_of(dark.surface),
        luminance_of(light.surface),
        luminance_of(middle.surface),
    );
    assert!(
        from + 0.2 < now && now < to - 0.2,
        "half way, the surface is between the schemes: {from} {now} {to}"
    );
    // The toolkit and our own surfaces are on the same frame.
    assert_eq!(
        ui.read(|_, cx| input_inks(cx)),
        inks_of(Scheme::Light, &middle)
    );
    let ground = ui.fill_at(point(px(400.), px(300.)));
    assert!(same_color(ground, middle.surface, 0.01), "{ground:?}");
    ui.read(|_, cx| assert_eq!(control_state(cx)["scheme_fading"], json!(true)));

    // Still on its way just before 240 ms, there at 240 ms and after.
    ui.advance(ms(100));
    ui.read(|_, cx| assert_ne!(cx.theme().colors, light, "not there at 220 ms"));
    ui.advance(ms(60));
    ui.read(|_, cx| {
        assert_eq!(cx.theme().colors, light);
        assert_eq!(control_state(cx)["scheme_fading"], json!(false));
    });
    assert_eq!(
        ui.read(|_, cx| input_inks(cx)),
        inks_of(Scheme::Light, &light)
    );
    assert!(same_color(code_plate(&mut ui), plate_of(&light), 0.01));
    let mut settled = ui.update(|_, _, cx| settled(cx));
    assert_eq!(settled.try_recv(), Ok(Some(())));
}

#[gpui_kit::test]
fn reduced_motion_switches_at_once(cx: &mut TestAppContext) {
    launch(cx, Some(Preference::Dark));
    cx.update(|cx| {
        set_motion(Motion::Reduce, cx);
        choose(Preference::Light, cx);
        assert_eq!(cx.theme().colors, colors_of(Scheme::Light));
        assert_eq!(control_state(cx)["scheme_fading"], json!(false));
        assert!(!toolkit_dark(cx));
        set_motion(Motion::Allow, cx);
    });
}

/// A newer switch starts from the colours on screen, so turning back
/// halfway never jumps (MOT-36: a newer flip replaces the running one).
#[gpui_kit::test]
fn an_interrupted_crossfade_turns_back_without_a_jump(cx: &mut TestAppContext) {
    launch(cx, Some(Preference::Dark));
    cx.update(|cx| choose(Preference::Light, cx));
    cx.executor().advance_clock(ms(100));
    cx.run_until_parked();
    let on_screen = cx.update(|cx| cx.theme().colors);
    assert_ne!(on_screen, colors_of(Scheme::Light));
    let mut waiting = cx.update(settled);
    cx.update(|cx| choose(Preference::Dark, cx));
    cx.update(|cx| {
        assert_eq!(cx.theme().scheme, Scheme::Dark);
        assert_eq!(cx.theme().colors, on_screen, "no jump at the turn");
    });
    cx.executor().advance_clock(ms(300));
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(cx.theme().colors, colors_of(Scheme::Dark)));
    assert_eq!(waiting.try_recv(), Ok(Some(())));
    // Choosing what is shown changes nothing.
    cx.update(|cx| {
        choose(Preference::Dark, cx);
        assert_eq!(control_state(cx)["scheme_fading"], json!(false));
    });
}

/// `window.scheme` is the person's choice of that scheme: it is stored, it
/// crossfades, and it answers once the crossfade is over, so a capture that
/// follows shows the scheme whole.
#[gpui_kit::test]
async fn the_control_surface_takes_the_path_of_a_choice(cx: &mut TestAppContext) {
    let hub = cx.update(install_events);
    launch(cx, Some(Preference::Dark));
    let mut ui = mount_shell(cx);
    let bridge = cx.update(|cx| Bridge::new(None, hub, cx));
    ui.frame();
    let read = bridge.window_scheme(SchemeParams::default()).await.unwrap();
    assert_eq!(read.scheme, WireScheme::Dark);

    let changed = bridge
        .window_scheme(SchemeParams {
            window: None,
            scheme: Some(WireScheme::Light),
        })
        .await
        .unwrap();
    assert_eq!(changed.scheme, WireScheme::Light);
    ui.read(|_, cx| {
        assert_eq!(
            cx.theme().colors,
            colors_of(Scheme::Light),
            "the fade is over"
        );
        assert!(!toolkit_dark(cx));
        assert_eq!(store::get(&PREFERENCE, cx), Preference::Light);
    });
    let state = bridge.state().await.unwrap();
    assert_eq!(
        state["settings"],
        json!({
            "scheme": "light",
            "appearance": "light",
            "system_scheme": "light",
            "toolkit_scheme": "light",
            "scheme_fading": false,
        })
    );
    // Every window reports it.
    let windows = bridge.window_list().await.unwrap();
    assert!(
        windows
            .windows
            .iter()
            .all(|window| window.scheme == WireScheme::Light)
    );
}

/// `appearance.set` chooses the appearance (Hideout's palette also offers
/// three entries for it; the palette is deferred);
/// an unknown value is refused with the values it takes, and the gallery,
/// where both schemes are reviewed, does not hold it back.
#[gpui_kit::test]
fn the_command_chooses_the_appearance(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    assert_eq!(
        run(&mut ui, "appearance.set", json!({ "appearance": "light" })),
        Ok(())
    );
    ui.advance(ms(300));
    ui.read(|_, cx| {
        assert_eq!(cx.theme().scheme, Scheme::Light);
        assert_eq!(store::get(&PREFERENCE, cx), Preference::Light);
    });
    for refused in [json!({ "appearance": "sepia" }), json!({})] {
        assert!(
            matches!(
                run(&mut ui, "appearance.set", refused.clone()),
                Err(Refusal::Arguments(_))
            ),
            "{refused}"
        );
    }
    run(&mut ui, "gallery.open", json!({})).unwrap();
    assert_eq!(
        run(&mut ui, "appearance.set", json!({ "appearance": "system" })),
        Ok(())
    );
    ui.read(|_, cx| assert_eq!(store::get(&PREFERENCE, cx), Preference::System));
    run(&mut ui, "gallery.close", json!({})).unwrap();
}

/// The whole window switches together: the sidebar's tint over the
/// backdrop and the fields' inks land on the new scheme.
#[gpui_kit::test]
fn the_window_lands_on_the_new_scheme_everywhere(cx: &mut TestAppContext) {
    let mut ui = mount_shell(cx);
    run(&mut ui, "appearance.set", json!({ "appearance": "light" })).unwrap();
    ui.advance(ms(300));
    let light = colors_of(Scheme::Light);
    let sidebar = ui.find("sidebar").bounds;
    let tint = ui.fill_at(point(
        px(sidebar.x + 4.),
        px(sidebar.y + sidebar.height - 4.),
    ));
    assert!(
        same_color(tint, light.sidebar_tint, 0.01),
        "the sidebar paints {tint:?}"
    );
    assert_eq!(
        ui.read(|_, cx| input_inks(cx)),
        inks_of(Scheme::Light, &light)
    );
}
