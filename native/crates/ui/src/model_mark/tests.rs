//! The mark's rules without a window, then the mark in a window: its size,
//! its words and its hover.

use super::*;
use crate::Scheme;
use crate::automation::Role;
use crate::testkit::{self, Harness, Options};
use gpui_kit::{AppContext as _, Context, Render, TestAppContext};

fn facts(provider: &str, model: &str, variant: Option<&str>, agent: Option<&str>) -> Facts {
    Facts::new(provider, model, variant, agent)
}

#[test]
fn the_model_initial_skips_the_brand_and_the_version() {
    let claude = Some(Brand::Claude);
    assert_eq!(model_initial(claude, "opus"), 'O');
    assert_eq!(model_initial(claude, "fable"), 'F');
    assert_eq!(model_initial(claude, "claude-sonnet-4-5"), 'S');
    assert_eq!(model_initial(claude, "claude-3-5-haiku-20241022"), 'H');
    assert_eq!(model_initial(claude, "anthropic/claude-opus-4"), 'O');
    let openai = Some(Brand::OpenAi);
    assert_eq!(model_initial(openai, "gpt-6.2-sol"), 'S');
    assert_eq!(model_initial(openai, "gpt-6.2-astra-fast"), 'A');
    assert_eq!(model_initial(openai, "o3"), 'O');
    // Only numbers left: the first of them.
    assert_eq!(model_initial(openai, "gpt-4o"), '4');
    assert_eq!(
        model_initial(Some(Brand::DeepSeek), "deepseek-v4.1-flash-free"),
        'F'
    );
    assert_eq!(model_initial(Some(Brand::Qwen), "qwen3-coder"), 'C');
    assert_eq!(model_initial(Some(Brand::OpenCode), "big-pickle"), 'B');
    assert_eq!(model_initial(None, "spark-2"), 'S');
    // Nothing at all: M, as the reference falls back.
    assert_eq!(model_initial(openai, "gpt"), 'M');
    assert_eq!(model_initial(None, ""), 'M');
}

#[test]
fn a_known_provider_wears_its_brand_letter_and_colour() {
    let mark = facts("claude-agent", "opus", Some("high"), Some("plan"));
    assert_eq!(mark.brand, Some(Brand::Claude));
    assert_eq!(mark.badge, 'C');
    assert_eq!(mark.color, Some(0xd97757));
    assert_eq!(mark.initial, 'O');
    assert_eq!(
        mark.steps,
        Some(Steps {
            filled: 3,
            levels: 5
        })
    );
    assert_eq!(mark.label, "Opus, High, Plan agent");

    // A black or white brand wears the text colour.
    let mark = facts("openai", "gpt-6.2-sol", Some("max"), None);
    assert_eq!((mark.badge, mark.initial, mark.color), ('O', 'S', None));
    let dark = crate::theme::Colors::dark();
    assert_eq!(mark.ink(&dark), dark.text);
    // The model reads as the chip names it, never by its id (D-045).
    assert_eq!(mark.label, "GPT 6.2 Sol, Max");
}

#[test]
fn an_unknown_provider_keeps_its_letter_and_a_colour_of_its_own() {
    let mark = facts("acme-labs", "spark-2", Some("high"), None);
    assert_eq!(mark.brand, None);
    assert_eq!(mark.badge, 'A');
    assert_eq!(mark.color, Some(brand::fallback_color("acme-labs")));
    assert_eq!(mark.initial, 'S');
    assert_eq!(
        mark.steps,
        Some(Steps {
            filled: 3,
            levels: 5
        })
    );
    assert_eq!(mark.label, "Spark 2, High");
}

/// D-045: the mark names the model by the chip's rule (`name`): the
/// server's name when its caller has one, else the identifier made
/// readable, never the identifier itself.
#[test]
fn the_mark_names_the_model_as_the_chip_does() {
    for (provider, model) in [
        ("claude-agent", "opus"),
        ("openai", "gpt-6.2-sol"),
        ("opencode", "big-pickle"),
        ("acme-labs", "spark-2"),
    ] {
        let mark = facts(provider, model, None, None);
        assert_eq!(mark.label, name::model(model, None), "{provider}/{model}");
        assert!(!mark.label.contains(model), "{}", mark.label);
    }
    let listed = Facts::named("claude-agent", "opus", Some("Opus 5"), Some("high"), None);
    assert_eq!(listed.label, "Opus 5, High");
    // The rest of the mark reads the identifier, whatever its name.
    assert_eq!(listed.initial, 'O');
    let mark = ModelMark::new("m", "claude-agent", "opus").name(Some("Opus 5"));
    assert_eq!(mark.facts().label, "Opus 5");
}

#[test]
fn an_unknown_effort_draws_no_pie_and_is_not_guessed() {
    // Not reported: no pie and no effort in the words, where the reference
    // would guess one from the model.
    let mark = facts("claude-agent", "opus", None, Some("build"));
    assert_eq!(mark.steps, None);
    assert_eq!(mark.label, "Opus, Build agent");
    // Reported but not a level: no pie, the words name it.
    let mark = facts("claude-agent", "opus", Some("fast"), None);
    assert_eq!(mark.steps, None);
    assert_eq!(mark.label, "Opus, Fast");
    // A blank agent says nothing.
    let mark = facts("claude-agent", "opus", Some("none"), Some("  "));
    assert_eq!(mark.label, "Opus");
}

#[test]
fn the_mark_measures_as_the_reference() {
    use crate::tokens::{mark, model_mark as geometry};
    use gpui_kit::px;
    assert_eq!(geometry::HEIGHT, px(18.));
    assert_eq!(geometry::BADGE, px(14.5));
    let width = geometry::BADGE_INSET + geometry::BADGE + geometry::GAP + geometry::STACK_WIDTH;
    assert!((width.as_f32() - 25.22).abs() < 0.001, "{width:?}");
    assert_eq!(geometry::STACK_HEIGHT, px(16.));
    assert_eq!(geometry::INITIAL, px(9.));
    assert_eq!(mark::PIE, px(7.5));
    // The stack spreads them to its ends: half a pixel of the initial's
    // line, empty under the letter, overlaps the pie, as in the reference.
    assert_eq!(
        geometry::INITIAL + mark::PIE - geometry::STACK_HEIGHT,
        px(0.5)
    );
}

/// Marks in a column: a known brand with an effort, one with no effort,
/// an unknown provider. Away from the window's corner, where the pointer
/// starts.
struct Marks;

impl Render for Marks {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .p(gpui_kit::px(40.))
            .gap(gpui_kit::px(8.))
            .child(
                ModelMark::new("mark.claude", "claude-agent", "opus")
                    .variant(Some("high"))
                    .agent(Some("plan")),
            )
            .child(ModelMark::new("mark.plain", "openai", "gpt-6.2-sol").variant(None::<&str>))
            .child(ModelMark::new("mark.acme", "acme-labs", "spark-2").agent(Some("build")))
    }
}

#[gpui_kit::test]
fn the_mark_is_18_high_and_says_its_words(cx: &mut TestAppContext) {
    for scheme in [Scheme::Dark, Scheme::Light] {
        testkit::init(cx, scheme);
        let options = Options::new(200., 200.).scheme(scheme);
        let mut ui = Harness::mount(cx, options, |_, cx| cx.new(|_| Marks));
        let tree = ui.frame();
        tree.assert_no_conflicts();
        assert_eq!(tree.unlabeled().count(), 0);
        let claude = tree.expect("mark.claude");
        assert_eq!(claude.role, Role::Text);
        assert_eq!(claude.label, "Opus, High, Plan agent");
        assert_eq!(claude.value.as_deref(), Some("claude-agent/opus"));
        assert_eq!(claude.description.as_deref(), Some("high"));
        assert!((claude.bounds.height - 18.).abs() < 0.51, "{claude:?}");
        assert!((claude.bounds.width - 25.22).abs() < 0.51, "{claude:?}");
        // The words name no chord: the mark runs nothing.
        assert_eq!(claude.command, None);
        for node in ["mark.claude", "mark.plain", "mark.acme"] {
            let label = tree.expect(node).label.to_lowercase();
            assert!(!label.contains("ctrl") && !label.contains("  "), "{label}");
        }
        assert_eq!(tree.expect("mark.plain").label, "GPT 6.2 Sol");
        assert_eq!(tree.expect("mark.plain").description, None);
        assert_eq!(tree.expect("mark.acme").label, "Spark 2, Build agent");

        // The badge's plate is a tint of the brand's ink.
        let colors = ui.read(|_, cx| cx.theme().colors);
        let ink = Facts::new("claude-agent", "opus", None, None).ink(&colors);
        let plate = Hsla {
            a: crate::tokens::model_mark::PLATE,
            ..ink
        };
        let fills: Vec<_> = ui
            .paint_within("mark.claude")
            .into_iter()
            .filter_map(|paint| paint.fill)
            .collect();
        assert!(
            fills
                .iter()
                .any(|fill| testkit::same_color(*fill, plate, 0.002)),
            "{scheme:?}: no plate in {fills:?}"
        );
    }
}

#[gpui_kit::test]
fn the_mark_answers_the_pointer_with_its_hover(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(200., 200.), |_, cx| cx.new(|_| Marks));
    assert!(!ui.find("mark.claude").states.hovered);
    ui.hover("mark.claude");
    assert!(ui.find("mark.claude").states.hovered);
    assert!(!ui.find("mark.plain").states.hovered);
    ui.hover("mark.plain");
    assert!(!ui.find("mark.claude").states.hovered);
    assert!(ui.find("mark.plain").states.hovered);
}
