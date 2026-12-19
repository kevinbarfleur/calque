//! The slash command list inside the composer card, driven as a person
//! drives it (CMP-23, F-087): its anatomy, the pointer moving the
//! selection, a click, a pressed row, the selected row brought into view,
//! and the lines that stand in for the rows.

use gpui_kit::component::input::TextareaState;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, IntoElement, MouseButton, Render, TestAppContext, Window};
use gpui_kit::{div, px};
use std::cell::RefCell;
use std::rc::Rc;
use ui::automation::{Node, Role};
use ui::list_text::StatusTone;
use ui::metrics::{
    SLASH_INSET, SLASH_MAX_HEIGHT, SLASH_PRESSED_OPACITY, SLASH_ROW, SLASH_ROW_RADIUS,
};
use ui::testkit::{Harness, Options, same_color};
use ui::{
    ActiveTheme as _, ComposerCard, ComposerCardState, SlashList, SlashListState, SlashRow,
    composer_card,
};

const CARD: &str = "probe.card";
const LIST: &str = "probe.card.slash";

fn row(name: &str) -> String {
    format!("{LIST}.item.{name}")
}

/// A card whose list shows `names`, or a status line in their place.
struct Probe {
    text: Entity<TextareaState>,
    card: ComposerCardState,
    list: SlashListState,
    names: Vec<&'static str>,
    status: Option<(&'static str, StatusTone)>,
    selected: Rc<RefCell<usize>>,
    picked: Rc<RefCell<Vec<usize>>>,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self
            .names
            .iter()
            .map(|name| {
                let description = (*name == "review").then(|| "review the changes".into());
                SlashRow::new(*name, description)
            })
            .collect();
        let (selected, picked) = (self.selected.clone(), self.picked.clone());
        let entity = cx.entity().downgrade();
        let mut list = SlashList::new(LIST, &self.list)
            .command("slash.complete")
            .rows(rows, *self.selected.borrow())
            .follow_pointer(move |index, _, cx| {
                *selected.borrow_mut() = index;
                if let Some(entity) = entity.upgrade() {
                    entity.update(cx, |_, cx| cx.notify());
                }
            })
            .on_pick(move |index, _, _| picked.borrow_mut().push(index));
        if let Some((text, tone)) = self.status {
            list = list.status(text, tone);
        }
        let card = ComposerCard::new(CARD, "Composer", &self.card)
            .text(
                &self.text,
                Node::new(format!("{CARD}.input"), Role::TextField, "Message"),
            )
            .above(list);
        div()
            .size_full()
            .p(px(40.))
            .bg(cx.theme().colors.surface)
            .child(div().w(px(560.)).child(card))
    }
}

fn probe(cx: &TestAppContext, names: Vec<&'static str>) -> Harness<Probe> {
    let mut ui = Harness::mount(cx, Options::new(700., 600.), |window, cx| {
        let text =
            cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, composer_card::MAX_LINES));
        cx.new(|_| Probe {
            text,
            card: ComposerCardState::new(),
            list: SlashListState::new(),
            names,
            status: None,
            selected: Rc::default(),
            picked: Rc::default(),
        })
    });
    ui.frame();
    ui.frame();
    ui
}

fn three() -> Vec<&'static str> {
    vec!["init", "review", "goal"]
}

fn nine() -> Vec<&'static str> {
    vec![
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ]
}

fn selected_rows(ui: &mut Harness<Probe>) -> Vec<String> {
    ui.frame()
        .children(LIST)
        .filter(|node| node.states.selected)
        .map(|node| node.label.to_string())
        .collect()
}

/// The fill of the quads drawn over the whole row, if any, and their
/// largest corner radius (a rounded quad may be painted as several clipped
/// strips of one shape).
fn row_fill(ui: &mut Harness<Probe>, id: &str) -> Option<(gpui_kit::Hsla, f32)> {
    let bounds = ui.find(id).bounds;
    let quads: Vec<_> = ui
        .paint()
        .into_iter()
        .filter(|paint| {
            (paint.bounds.x - bounds.x).abs() < 0.6
                && (paint.bounds.y - bounds.y).abs() < 0.6
                && (paint.bounds.width - bounds.width).abs() < 0.6
                && (paint.bounds.height - bounds.height).abs() < 0.6
                && paint.fill.is_some_and(|fill| fill.a > 0.)
        })
        .collect();
    let fill = quads.first()?.fill?;
    let radius = quads
        .iter()
        .map(|paint| paint.corner_radii[0])
        .fold(0., f32::max);
    Some((fill, radius))
}

#[gpui_kit::test]
fn the_list_sits_above_the_text_with_rows_on_the_text_axis(cx: &mut TestAppContext) {
    let mut ui = probe(cx, three());
    let tree = ui.frame();
    let list = tree.expect(LIST);
    assert_eq!((list.role, &*list.label), (Role::List, "Commands"));
    assert_eq!(
        list.value.as_deref(),
        Some("init"),
        "its value names the selection"
    );
    assert_eq!(list.parent.as_deref(), Some(CARD));
    let (card, input) = (
        tree.expect(CARD).bounds,
        tree.expect("probe.card.input").bounds,
    );
    assert!(list.bounds.y >= card.y && list.bounds.y + list.bounds.height <= input.y);
    let review = tree.expect(&row("review"));
    assert_eq!((review.role, &*review.label), (Role::Row, "/review"));
    assert_eq!(review.description.as_deref(), Some("review the changes"));
    assert_eq!(review.command.as_deref(), Some("slash.complete"));
    assert_eq!(review.bounds.height, SLASH_ROW.as_f32());
    // 6 from the card at the top and the sides.
    let first = tree.expect(&row("init")).bounds;
    assert!((first.y - list.bounds.y - SLASH_INSET.as_f32()).abs() < 0.6);
    assert!((first.x - list.bounds.x - SLASH_INSET.as_f32()).abs() < 0.6);
    // Three rows: no cap reached.
    assert!(
        (list.bounds.height - (SLASH_INSET + SLASH_ROW * 3.).as_f32()).abs() < 0.6,
        "{}",
        list.bounds.height
    );
    // The first row is selected, on the ghost hover wash, rounded 10; the
    // others are clear. The selection is the list's focus indicator.
    let init = tree.expect(&row("init"));
    assert!(init.states.selected && init.states.focus_visible);
    let colors = ui.read(|_, cx| cx.theme().colors);
    let (fill, radius) = row_fill(&mut ui, &row("init")).expect("the selected row is filled");
    assert!(same_color(fill, colors.wash(colors.state.hover), 0.01));
    assert_eq!(radius, SLASH_ROW_RADIUS.as_f32());
    assert!(
        row_fill(&mut ui, &row("goal")).is_none(),
        "an unselected row is clear"
    );
    ui.frame().assert_no_conflicts();
}

#[gpui_kit::test]
fn four_rows_and_a_half_show_then_the_list_scrolls(cx: &mut TestAppContext) {
    let mut ui = probe(cx, nine());
    let list = ui.find(LIST).bounds;
    assert_eq!(list.height, SLASH_MAX_HEIGHT.as_f32());
    let five = ui.find(&row("five")).bounds;
    assert!(
        five.y < list.y + list.height && five.y + five.height > list.y + list.height,
        "the fifth row is cut in half: {five:?} in {list:?}"
    );
}

#[gpui_kit::test]
fn the_pointer_moves_the_selection_and_a_click_picks(cx: &mut TestAppContext) {
    let mut ui = probe(cx, three());
    ui.hover(row("goal").as_str());
    assert_eq!(selected_rows(&mut ui), ["/goal"]);
    assert!(ui.find(&row("goal")).states.hovered);
    ui.hover(row("review").as_str());
    assert_eq!(selected_rows(&mut ui), ["/review"]);
    ui.click(row("review").as_str());
    assert_eq!(*ui.read(|probe, _| probe.picked.borrow().clone()), [1]);
}

#[gpui_kit::test]
fn a_pressed_row_shows_at_sixty_percent(cx: &mut TestAppContext) {
    let mut ui = probe(cx, three());
    ui.hover(row("goal").as_str());
    let (rest, _) = row_fill(&mut ui, &row("goal")).expect("selected under the pointer");
    ui.mouse_down(row("goal").as_str(), MouseButton::Left);
    let pressed = ui.find(&row("goal"));
    assert!(pressed.states.pressed);
    let (fill, _) = row_fill(&mut ui, &row("goal")).expect("still filled");
    assert!(
        (fill.a - rest.a * SLASH_PRESSED_OPACITY).abs() < 0.01,
        "{} against {}",
        fill.a,
        rest.a
    );
    ui.mouse_up(row("goal").as_str(), MouseButton::Left);
    assert!(!ui.find(&row("goal")).states.pressed);
}

#[gpui_kit::test]
fn a_row_the_keys_select_is_brought_into_view(cx: &mut TestAppContext) {
    let mut ui = probe(cx, nine());
    let inside = |ui: &mut Harness<Probe>, name: &str| {
        let tree = ui.frame();
        let (list, item) = (tree.expect(LIST).bounds, tree.expect(&row(name)).bounds);
        item.y >= list.y - 0.5 && item.y + item.height <= list.y + list.height + 0.5
    };
    assert!(!inside(&mut ui, "nine"));
    ui.update(|probe, _, cx| {
        *probe.selected.borrow_mut() = 8;
        probe.list.reveal(8);
        cx.notify();
    });
    ui.frame();
    assert!(inside(&mut ui, "nine"));
    assert!(!inside(&mut ui, "one"));
    ui.update(|probe, _, cx| {
        *probe.selected.borrow_mut() = 0;
        probe.list.reveal(0);
        cx.notify();
    });
    ui.frame();
    assert!(inside(&mut ui, "one"));
}

#[gpui_kit::test]
fn a_status_line_stands_in_for_the_rows(cx: &mut TestAppContext) {
    let mut ui = probe(cx, three());
    for (text, tone) in [
        ("Loading commands", StatusTone::Muted),
        ("No matching command", StatusTone::Muted),
        ("The commands could not be read", StatusTone::Danger),
    ] {
        ui.update(|probe, _, cx| {
            probe.status = Some((text, tone));
            cx.notify();
        });
        let tree = ui.frame();
        let status = tree.expect("probe.card.slash.status");
        assert_eq!((status.role, &*status.label), (Role::Status, text));
        assert_eq!(status.value.as_deref(), Some(tone.key()));
        assert_eq!(status.bounds.height, SLASH_ROW.as_f32());
        assert_eq!(
            tree.children(LIST)
                .filter(|node| node.role == Role::Row)
                .count(),
            0
        );
        assert!(tree.expect(LIST).value.is_none(), "no row is selected");
    }
}
