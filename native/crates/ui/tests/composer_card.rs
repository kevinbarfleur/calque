//! The composer card driven as a person drives it: text typed into its
//! message box, the wheel over its tools, the pointer and the keyboard on
//! its controls, at every width. Heights and widths are read from the
//! automation tree, the card's own state and the painted frame.

use gpui_kit::component::input::TextareaState;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Entity, IntoElement, Render, TestAppContext, Window, div, point, px,
};
use std::time::Duration;
use ui::automation::{Node, Role};
use ui::composer_card::{self, Fades};
use ui::metrics::{
    COMPOSER_CONTROL, COMPOSER_EDGE_FADE, COMPOSER_RESTING_HEIGHT, COMPOSER_TEXT, COMPOSER_TEXT_MAX,
};
use ui::motion::{Preference, set_preference};
use ui::testkit::{Harness, Options};
use ui::{
    ActiveTheme as _, ComposerCard, ComposerCardState, IconButton, IconButtonVariant, IconName,
    ModelFit, Pill, Symbol,
};

const CARD: &str = "probe.card";
const INPUT: &str = "probe.input";
const SEND: &str = "probe.send";
const LEADING: &str = "probe.card.leading";
const TRAILING: &str = "probe.card.trailing";

/// What the probe draws.
#[derive(Clone, Copy)]
struct Config {
    width: f32,
    /// How many chips the leading group holds.
    tools: usize,
    min_lines: usize,
    running: bool,
    /// The message box cannot take a message now (F-084).
    inert: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            width: 560.,
            tools: 0,
            min_lines: 1,
            running: false,
            inert: false,
        }
    }
}

/// A composer card in a box of the configured width, on the theme's ground.
struct Probe {
    text: Entity<TextareaState>,
    state: ComposerCardState,
    config: Config,
}

fn chip(fit: ModelFit) -> AnyElement {
    let label = match fit {
        ModelFit::Full => "Claude Sonnet 4.5 High",
        ModelFit::Name | ModelFit::Mark => "Claude Sonnet 4.5",
    };
    Pill::new("probe.model", label)
        .icon(IconName::Sparkles)
        .chevron()
        .compact(fit == ModelFit::Mark)
        .into_any_element()
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let config = self.config;
        let value = self.text.read(cx).value();
        let mut card = ComposerCard::new(CARD, "Composer", &self.state)
            .min_lines(config.min_lines)
            .inert(config.inert)
            .text(
                &self.text,
                Node::new(INPUT, Role::TextField, "Message the agent").value(value.clone()),
            )
            .model(|fit, _, _| chip(fit));
        for index in 0..config.tools {
            card = card.leading(Pill::new(
                format!("probe.tool.{index}"),
                format!("Tool {index}"),
            ));
        }
        if config.running {
            card = card.action(
                IconButton::new("probe.stop", Symbol::Stop, "Stop")
                    .variant(IconButtonVariant::Solid),
            );
        }
        let card = card.action(
            IconButton::new(SEND, Symbol::Send, "Send")
                .variant(IconButtonVariant::Solid)
                .disabled(value.trim().is_empty()),
        );
        div()
            .size_full()
            .p(px(40.))
            .bg(cx.theme().colors.surface)
            .child(div().w(px(config.width)).child(card))
    }
}

fn probe(cx: &TestAppContext, config: Config) -> Harness<Probe> {
    let mut ui = Harness::mount(cx, Options::new(900., 600.), move |window, cx| {
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Message the agent")
                .auto_grow(1, composer_card::MAX_LINES)
        });
        cx.new(|_| Probe {
            text,
            state: ComposerCardState::new(),
            config,
        })
    });
    // The first frame measures the text; the second shows its height.
    ui.frame();
    ui.frame();
    ui
}

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn reduce_motion(ui: &mut Harness<Probe>, reduce: bool) {
    let preference = if reduce {
        Preference::Reduce
    } else {
        Preference::Allow
    };
    ui.cx().update(|cx| set_preference(preference, cx));
    ui.settle();
}

/// The text box's height as the card last drew it.
fn text_height(ui: &mut Harness<Probe>) -> f32 {
    ui.frame();
    ui.read(|probe, _| probe.state.height().expect("measured").as_f32())
}

fn type_lines(ui: &mut Harness<Probe>, lines: usize) {
    ui.click(INPUT);
    let text = (1..=lines)
        .map(|line| format!("Line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(ui.insert_text(&text));
}

fn set_width(ui: &mut Harness<Probe>, width: f32) {
    ui.update(|probe, _, cx| {
        probe.config.width = width;
        cx.notify();
    });
    // A width is measured on one frame and followed on the next.
    ui.frame();
    ui.frame();
}

#[gpui_kit::test]
fn at_rest_the_card_holds_one_line_over_its_control_row(cx: &mut TestAppContext) {
    let mut ui = probe(cx, Config::default());
    let tree = ui.frame();
    tree.assert_no_conflicts();
    let card = tree.expect(CARD);
    assert_eq!(card.role, Role::Region);
    assert_eq!(card.label, "Composer");
    // 16 above the text, a line of 22, 12 under it, the 40 px row.
    assert_eq!(card.bounds.height, COMPOSER_RESTING_HEIGHT.as_f32());
    assert_eq!(text_height(&mut ui), COMPOSER_TEXT.1.as_f32());
    let input = tree.expect(INPUT);
    assert_eq!(input.parent.as_deref(), Some(CARD));
    // Without tools there is no leading group; the trailing cluster ends
    // the row 10 px from the card's edge, its controls 28 px tall.
    assert!(!tree.contains(LEADING));
    let send = tree.expect(SEND);
    assert_eq!(send.parent.as_deref(), Some(TRAILING));
    assert_eq!(send.bounds.height, COMPOSER_CONTROL.as_f32());
    assert_eq!(
        card.bounds.x + card.bounds.width - (send.bounds.x + send.bounds.width),
        10.
    );
    // The row's controls sit 12 px above the card's foot.
    assert_eq!(
        card.bounds.y + card.bounds.height - (send.bounds.y + send.bounds.height),
        12.
    );
    assert_eq!(tree.expect(TRAILING).value.as_deref(), Some("full"));
    // The plate: the raised fill, radius 24 on every corner.
    let raised = ui.read(|_, cx: &App| cx.theme().colors.raised);
    let plate = ui
        .paint_within(CARD)
        .into_iter()
        // The renderer draws a rounded quad as its middle and its rounded
        // edges, each clipped: an edge carries the radii.
        .find(|paint| {
            paint.fill == Some(raised)
                && paint.bounds.height == card.bounds.height
                && paint.corner_radii.iter().any(|radius| *radius > 0.)
        })
        .expect("the card's plate");
    assert_eq!(plate.corner_radii, [24.; 4]);
}

#[gpui_kit::test]
fn the_text_grows_on_the_spring_and_stops_at_six_lines(cx: &mut TestAppContext) {
    let mut ui = probe(cx, Config::default());
    let line = COMPOSER_TEXT.1.as_f32();
    type_lines(&mut ui, 3);
    // The frame that measures the new text sets the spring off.
    ui.frame();
    let start = text_height(&mut ui);
    ui.advance(ms(60));
    let during = text_height(&mut ui);
    assert!(
        line <= start && start < during && during < line * 3.,
        "{start} then {during}"
    );
    // The control surface reports where the box goes, and the frame apart.
    let state = ui.read(|probe, _| probe.state.control_state());
    assert_eq!(state["height"].as_f64(), Some(f64::from(line * 3.)));
    assert_eq!(state["moving"].as_f64(), Some(f64::from(during)));
    assert!(ui.read(|probe, _| probe.state.settling().as_f32()) > 0.);
    ui.advance(ms(1000));
    assert_eq!(text_height(&mut ui), line * 3.);
    ui.read(|probe, _| assert_eq!(probe.state.settling().as_f32(), 0.));
    assert_eq!(
        ui.find(CARD).bounds.height,
        COMPOSER_RESTING_HEIGHT.as_f32() + line * 2.
    );
    ui.read(|probe, _| {
        assert_eq!(probe.state.target().map(|t| t.as_f32()), Some(line * 3.));
    });

    // Ten lines: the box stops at 132 px and the text scrolls inside it.
    ui.press("ctrl-a");
    assert!(ui.insert_text(&["More"; 10].join("\n")));
    ui.frame();
    ui.advance(ms(1000));
    assert_eq!(text_height(&mut ui), COMPOSER_TEXT_MAX.as_f32());

    // Emptied, it springs back to one line.
    ui.press("ctrl-a");
    ui.press("backspace");
    ui.frame();
    ui.advance(ms(1000));
    assert_eq!(text_height(&mut ui), line);
}

#[gpui_kit::test]
fn under_reduced_motion_the_text_takes_its_height_at_once(cx: &mut TestAppContext) {
    let mut ui = probe(cx, Config::default());
    reduce_motion(&mut ui, true);
    type_lines(&mut ui, 4);
    ui.frame();
    assert_eq!(text_height(&mut ui), COMPOSER_TEXT.1.as_f32() * 4.);
    reduce_motion(&mut ui, false);
}

#[gpui_kit::test]
fn a_new_chat_card_keeps_three_lines(cx: &mut TestAppContext) {
    let mut ui = probe(
        cx,
        Config {
            min_lines: 3,
            ..Config::default()
        },
    );
    let line = COMPOSER_TEXT.1.as_f32();
    assert_eq!(text_height(&mut ui), line * 3.);
    type_lines(&mut ui, 2);
    ui.frame();
    ui.advance(ms(1000));
    assert_eq!(text_height(&mut ui), line * 3.);
    // A press anywhere in the three lines reaches the text, which starts
    // at their top.
    let input = ui.find(INPUT);
    assert_eq!(input.bounds.height, line * 3.);
    let first = ui
        .read(|probe, cx| probe.text.read(cx).range_to_bounds(&(0..1)))
        .expect("the first character is laid out");
    assert!(
        (first.origin.y.as_f32() - input.bounds.y).abs() < 1.,
        "the text starts at {} in a box at {}",
        first.origin.y.as_f32(),
        input.bounds.y
    );
}

#[gpui_kit::test]
fn the_tools_scroll_under_their_edge_fades(cx: &mut TestAppContext) {
    let mut ui = probe(
        cx,
        Config {
            width: 320.,
            tools: 6,
            ..Config::default()
        },
    );
    let tree = ui.frame();
    let leading = tree.expect(LEADING);
    assert_eq!(leading.role, Role::Region);
    assert_eq!(leading.value.as_deref(), Some(Fades::After.key()));
    // The group shrank to the room the trailing cluster leaves it.
    let trailing = tree.expect(TRAILING);
    assert!(leading.bounds.x + leading.bounds.width <= trailing.bounds.x);
    // A fade covers the group's last 24 px, over the tools that run on.
    ui.advance(ms(400));
    let fade = ui.paint_within(LEADING).into_iter().find(|paint| {
        paint.fill.is_none()
            && paint.bounds.width == COMPOSER_EDGE_FADE.as_f32()
            && (paint.bounds.x + paint.bounds.width - (leading.bounds.x + leading.bounds.width))
                .abs()
                < 0.5
    });
    assert!(fade.is_some(), "no fade at the group's end");

    // The wheel turned toward the person scrolls the tools sideways.
    ui.scroll(LEADING, point(px(0.), px(-60.)));
    ui.frame();
    assert_eq!(ui.find(LEADING).value.as_deref(), Some(Fades::Both.key()));
    ui.scroll(LEADING, point(px(0.), px(-2000.)));
    ui.frame();
    assert_eq!(ui.find(LEADING).value.as_deref(), Some(Fades::Before.key()));
    ui.read(|probe, _| assert_eq!(probe.state.fades(), Fades::Before));

    // Wide enough for every tool: no fade.
    set_width(&mut ui, 860.);
    assert_eq!(ui.find(LEADING).value.as_deref(), Some(Fades::None.key()));
}

#[gpui_kit::test]
fn the_trailing_cluster_never_shrinks_and_the_model_chip_gives_way(cx: &mut TestAppContext) {
    let mut ui = probe(
        cx,
        Config {
            tools: 4,
            running: true,
            ..Config::default()
        },
    );
    let mut fits = Vec::new();
    for width in [820., 560., 420., 340., 300., 260., 220., 180.] {
        set_width(&mut ui, width);
        let tree = ui.frame();
        let card = tree.expect(CARD);
        let trailing = tree.expect(TRAILING);
        let send = tree.expect(SEND);
        let stop = tree.expect("probe.stop");
        let model = tree.expect("probe.model");
        // Every control of the cluster keeps its size and stays on the card.
        for control in [&send, &stop] {
            assert_eq!(control.bounds.width, COMPOSER_CONTROL.as_f32(), "{width}");
        }
        assert!(
            send.bounds.x + send.bounds.width <= card.bounds.x + card.bounds.width,
            "{width}: send leaves the card"
        );
        assert!(model.bounds.x >= trailing.bounds.x, "{width}");
        let sum = model.bounds.width + stop.bounds.width + send.bounds.width + 16.;
        assert!(
            (trailing.bounds.width - sum).abs() < 0.5,
            "{width}: the cluster is {} wide for {sum}",
            trailing.bounds.width
        );
        // The leading group keeps at least its first tool while it can.
        let leading = tree.expect(LEADING);
        assert!(
            leading.bounds.width <= trailing.bounds.x - card.bounds.x,
            "{width}"
        );
        let fit = trailing.value.clone().unwrap_or_default();
        assert_eq!(
            ui.read(|probe, _| probe.state.fit().key().to_string()),
            fit.to_string()
        );
        fits.push(fit.to_string());
        if fit == "mark" {
            // The mark keeps the model's name as its label and tooltip.
            assert_eq!(model.label, "Claude Sonnet 4.5");
        }
    }
    // Widest first: whole, then without the effort, then the mark alone.
    assert_eq!(fits.first().map(String::as_str), Some("full"));
    assert!(fits.contains(&"name".to_string()), "{fits:?}");
    assert_eq!(fits.last().map(String::as_str), Some("mark"));
    let order = |fit: &str| ["full", "name", "mark"].iter().position(|f| *f == fit);
    assert!(
        fits.windows(2)
            .all(|pair| order(&pair[0]) <= order(&pair[1])),
        "{fits:?}"
    );
}

#[gpui_kit::test]
fn its_controls_answer_hover_focus_and_say_when_they_are_disabled(cx: &mut TestAppContext) {
    let mut ui = probe(
        cx,
        Config {
            tools: 2,
            ..Config::default()
        },
    );
    // Send is disabled while the box is empty, and enabled with text.
    assert!(ui.find(SEND).states.disabled);
    type_lines(&mut ui, 1);
    assert!(!ui.find(SEND).states.disabled);
    // Hover lights a tool and the model chip.
    ui.hover("probe.tool.0");
    assert!(ui.find("probe.tool.0").states.hovered);
    ui.hover("probe.model");
    assert!(ui.find("probe.model").states.hovered);
    assert!(!ui.find("probe.tool.0").states.hovered);
    // The keyboard rings the control it reaches; a click does not.
    ui.click("probe.tool.1");
    assert!(!ui.find("probe.tool.1").states.focus_visible);
    ui.press("tab");
    let tree = ui.frame();
    let ringed: Vec<_> = ["probe.tool.0", "probe.tool.1", "probe.model", SEND]
        .into_iter()
        .filter(|id| tree.expect(id).states.focus_visible)
        .collect();
    assert_eq!(ringed.len(), 1, "{ringed:?}");
}

#[gpui_kit::test]
fn both_schemes_draw_the_card_on_the_raised_fill(cx: &mut TestAppContext) {
    for scheme in [ui::Scheme::Dark, ui::Scheme::Light] {
        ui::testkit::init(cx, scheme);
        let mut ui = probe(cx, Config::default());
        let raised = ui.read(|_, cx: &App| cx.theme().colors.raised);
        let card = ui.find(CARD);
        let plate = ui
            .paint_within(CARD)
            .into_iter()
            .find(|paint| paint.fill == Some(raised) && paint.bounds.height == card.bounds.height);
        assert!(plate.is_some(), "{scheme:?}");
    }
}

#[gpui_kit::test]
fn an_inert_card_dims_its_text_and_still_takes_typing(cx: &mut TestAppContext) {
    let inert =
        |ui: &mut Harness<Probe>| ui.read(|probe, _| probe.state.control_state()["inert"].clone());
    let mut ui = probe(cx, Config::default());
    assert_eq!(inert(&mut ui), false);

    let mut ui = probe(
        cx,
        Config {
            inert: true,
            ..Config::default()
        },
    );
    let tree = ui.frame();
    // Nothing moves: the card keeps its height, and the box is not
    // disabled (CMP-05). The text is drawn at the inert opacity, which the
    // headless frame does not paint as quads, so the card reports it.
    assert_eq!(
        tree.expect(CARD).bounds.height,
        COMPOSER_RESTING_HEIGHT.as_f32()
    );
    assert!(!tree.expect(INPUT).states.disabled);
    assert_eq!(inert(&mut ui), true);
    // The box still takes typing: only its look changes.
    ui.click(INPUT);
    assert!(ui.insert_text("Still typed"));
    assert_eq!(
        ui.read(|probe, cx| probe.text.read(cx).value().to_string()),
        "Still typed"
    );
    assert_eq!(
        ui.frame().expect(INPUT).value.as_deref(),
        Some("Still typed")
    );

    // Taking text again, it shows plain.
    ui.update(|probe, _, cx| {
        probe.config.inert = false;
        cx.notify();
    });
    ui.frame();
    assert_eq!(inert(&mut ui), false);
}
