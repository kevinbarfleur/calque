//! The virtual list in a window (F-057; LST-07, PRM-18): a column of a
//! thousand items of two kinds builds only those in view, each at its kind's
//! height under a measured lead; the wheel brings others; a reveal brings an
//! item far down into view under its inset; an item kept alive keeps the
//! keyboard while scrolled away; and a folding group's height follows its
//! fold's spring (one of the list's own folds), the items below gliding
//! with it, at once under reduced motion.

use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, IntoElement, Pixels, Render, TestAppContext, Window, div, point, px,
};
use std::time::Duration;
use ui::automation::{Node, Role, Tree};
use ui::motion::fold::{self, Moves};
use ui::testkit::{Harness, Options};
use ui::virtual_list::{Content, Draw, Kind, VirtualList};
use ui::{Automation as _, ListRow};

const ITEMS: usize = 1000;
/// Every tenth item is a header.
const HEADER: f32 = 32.;
const ROW: f32 = 30.;
/// The lead above the items.
const LEAD: f32 = 50.;
/// The window's height: the band the list builds.
const HEIGHT: f32 = 600.;

#[derive(Clone, Copy)]
enum Item {
    Header(usize),
    Row(usize),
}

impl Kind for Item {
    fn height(&self) -> Pixels {
        match self {
            Item::Header(_) => px(HEADER),
            Item::Row(_) => px(ROW),
        }
    }
}

fn item(index: usize) -> Item {
    if index.is_multiple_of(10) {
        Item::Header(index)
    } else {
        Item::Row(index)
    }
}

/// Builds the items as rows that take the keyboard, and the folding group
/// as a region.
struct Rows;

impl Draw<Item, &'static str> for Rows {
    fn item(&mut self, item: &Item) -> AnyElement {
        match item {
            Item::Header(index) => div()
                .size_full()
                .automation(Node::new(
                    format!("list.header.{index}"),
                    Role::Heading,
                    format!("Header {index}"),
                ))
                .into_any_element(),
            Item::Row(index) => {
                ListRow::new(format!("list.row.{index}"), format!("Row {index}")).into_any_element()
            }
        }
    }

    fn group(&mut self, group: &&'static str, body: Div) -> AnyElement {
        body.automation(Node::new(*group, Role::Region, *group))
            .into_any_element()
    }
}

/// A list of a thousand items whose first ten fold, under a lead. Its fold
/// is one of the list's own (`fold::Folds`), as the chat list's are.
struct List {
    state: VirtualList<usize>,
    folds: fold::Folds,
    open: bool,
    keep: Vec<usize>,
}

impl Render for List {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.folds.begin();
        let shown = self.folds.progress(1, self.open, Moves::Always, window, cx);
        self.folds.end();
        let mut content = Content::new();
        if self.open || shown > 0. {
            content.group("list.fold", shown);
            for index in 0..10 {
                content.keyed(index, item(index));
            }
            content.end();
        }
        for index in 10..ITEMS {
            content.keyed(index, item(index));
        }
        let lead =
            div()
                .w_full()
                .h(px(LEAD))
                .automation(Node::new("list.lead", Role::Notice, "Lead"));
        div().w(px(300.)).h_full().child(
            self.state
                .view("list", content)
                .lead([lead.into_any_element()])
                .keep(self.keep.clone())
                .build(&mut Rows, window)
                .size_full()
                .automation(Node::new("list", Role::List, "List")),
        )
    }
}

fn mount(cx: &TestAppContext) -> Harness<List> {
    let mut ui = Harness::mount(cx, Options::new(400., HEIGHT), |_, cx| {
        cx.new(|_| List {
            state: VirtualList::default(),
            folds: fold::Folds::default(),
            open: true,
            keep: Vec::new(),
        })
    });
    ui.frame();
    ui.advance(Duration::from_secs(1));
    ui.frame();
    ui
}

/// The indexes of the rows and headers the frame drew.
fn drawn(tree: &Tree) -> Vec<usize> {
    tree.nodes
        .iter()
        .filter_map(|node| {
            let id = node.id.as_ref();
            id.strip_prefix("list.row.")
                .or_else(|| id.strip_prefix("list.header."))?
                .parse()
                .ok()
        })
        .collect()
}

/// The top of an item in the column, under the lead: nine headers, then
/// nine rows, in each run of ten.
fn top(index: usize) -> f32 {
    let headers = index.div_ceil(10);
    LEAD + headers as f32 * HEADER + (index - headers) as f32 * ROW
}

fn scrolled(ui: &mut Harness<List>) -> f32 {
    ui.read(|list, _| -list.state.scroll().offset().y.as_f32())
}

#[gpui_kit::test]
fn only_the_items_in_view_are_built_at_their_kinds_height(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let tree = ui.frame();
    let shown = drawn(&tree);
    // 600 px of window: the lead and about twenty items.
    assert!(shown.len() <= 21, "{} items built", shown.len());
    assert_eq!(shown.first(), Some(&0));
    let drawn_state = ui.read(|list, _| list.state.drawn());
    assert_eq!(drawn_state.items, ITEMS);
    assert_eq!(drawn_state.built, shown.len());
    assert_eq!(drawn_state.height, px(top(ITEMS) - LEAD));
    // Each sits under the lead at its kind's height.
    let list = tree.expect("list").bounds.y;
    for index in [0, 1, 9, 10, 11] {
        let id = match item(index) {
            Item::Header(_) => format!("list.header.{index}"),
            Item::Row(_) => format!("list.row.{index}"),
        };
        let bounds = tree.expect(&id).bounds;
        assert!(
            (bounds.y - list - top(index)).abs() < 0.5,
            "{id} at {}",
            bounds.y
        );
        let height = item(index).height().as_f32();
        assert!(
            (bounds.height - height).abs() < 0.5,
            "{id} {}",
            bounds.height
        );
    }

    // The wheel far down builds the items it brings.
    ui.scroll("list", point(px(0.), px(-20_000.)));
    let tree = ui.frame();
    let shown = drawn(&tree);
    assert!(shown.len() <= 21, "{} items built", shown.len());
    assert!(!shown.contains(&0));
    // The lead is laid out as any element: scrolled away with the items.
    assert!(tree.expect("list.lead").states.clipped);
    let first = *shown.first().unwrap();
    // The first item built is the one across the view's top edge.
    assert!(top(first) <= 20_000. && top(first + 1) > 20_000., "{first}");
}

#[gpui_kit::test]
fn a_reveal_brings_an_item_far_down_into_view(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let inset = px(16.);
    ui.update(|list, _, cx| {
        list.state.reveal(901, inset);
        cx.notify();
    });
    let tree = ui.frame();
    let list = tree.expect("list").bounds;
    let row = tree.expect("list.row.901").bounds;
    // From above the view: it comes to the bottom edge.
    assert!((row.y + row.height - (list.y + list.height)).abs() < 0.5);
    assert!(!ui.read(|list, _| list.state.has_request()));
    // Back up to an item above the view: it comes under the inset.
    ui.update(|list, _, cx| {
        list.state.reveal(501, inset);
        cx.notify();
    });
    let tree = ui.frame();
    let row = tree.expect("list.row.501").bounds;
    assert!((row.y - (list.y + inset.as_f32())).abs() < 0.5);
    assert!((scrolled(&mut ui) - (top(501) - inset.as_f32())).abs() < 0.5);
    // An item in view stays where it is.
    let before = scrolled(&mut ui);
    ui.update(|list, _, cx| {
        list.state.reveal(503, inset);
        cx.notify();
    });
    ui.frame();
    assert_eq!(scrolled(&mut ui), before);
    // An item near the top takes the list back to its top.
    ui.update(|list, _, cx| {
        list.state.reveal(1, inset);
        cx.notify();
    });
    ui.frame();
    assert_eq!(scrolled(&mut ui), 0.);
}

#[gpui_kit::test]
fn an_item_kept_alive_keeps_the_keyboard_out_of_view(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    ui.update(|list, _, cx| {
        list.keep = vec![3];
        cx.notify();
    });
    ui.frame();
    ui.update(|_, window, cx| {
        let handle = ui::automation::focus_handle(window, "list.row.3").expect("a row");
        window.focus(&handle, cx);
    });
    assert!(ui.frame().expect("list.row.3").states.focused);
    ui.scroll("list", point(px(0.), px(-10_000.)));
    let tree = ui.frame();
    let kept = tree.expect("list.row.3");
    assert!(
        kept.states.focused && kept.states.clipped,
        "{:?}",
        kept.states
    );
    assert!(!tree.contains("list.row.4"), "its neighbours are gone");
    let focused = ui.update(|_, window, _| ui::automation::focused(window));
    assert_eq!(
        focused.map(|(id, _)| id.to_string()).as_deref(),
        Some("list.row.3")
    );
}

#[gpui_kit::test]
fn a_folding_group_follows_its_spring_and_the_items_below_glide(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    let full = top(10) - LEAD;
    let list = ui.frame().expect("list").bounds.y;
    let below = |tree: &Tree| tree.expect("list.header.10").bounds.y - list - LEAD;
    assert!((below(&ui.frame()) - full).abs() < 0.5);
    ui.update(|list, _, cx| {
        list.open = false;
        cx.notify();
    });
    ui.frame();
    ui.advance(Duration::from_millis(120));
    let tree = ui.frame();
    let group = tree.expect("list.fold").bounds.height;
    // About half way on the fold's spring, the item below glides with it,
    // and the group's first item is still drawn, cut by its bottom.
    assert!(
        group > full * 0.2 && group < full * 0.8,
        "{group} of {full}"
    );
    assert!((below(&tree) - group).abs() < 0.5);
    assert!(tree.contains("list.header.0"));
    ui.advance(Duration::from_secs(1));
    let tree = ui.frame();
    assert!(
        !tree.contains("list.fold"),
        "closed at rest, it is left out"
    );
    assert!(below(&tree).abs() < 0.5);
    // Open again: it grows back to its full height.
    ui.update(|list, _, cx| {
        list.open = true;
        cx.notify();
    });
    ui.frame();
    ui.advance(Duration::from_millis(120));
    let tree = ui.frame();
    let group = tree.expect("list.fold").bounds.height;
    assert!(group > 0. && group < full, "{group}");
    ui.advance(Duration::from_secs(1));
    assert!((below(&ui.frame()) - full).abs() < 0.5);
}

#[gpui_kit::test]
fn the_lists_folds_land_at_once_under_reduced_motion_and_forget_the_unasked(
    cx: &mut TestAppContext,
) {
    let mut ui = mount(cx);
    ui.cx()
        .update(|cx| ui::motion::set_preference(ui::motion::Preference::Reduce, cx));
    ui.update(|list, _, cx| {
        list.open = false;
        cx.notify();
    });
    let tree = ui.frame();
    assert!(!tree.contains("list.fold"), "closed at once");
    assert!(tree.contains("list.header.10"));
    ui.cx()
        .update(|cx| ui::motion::set_preference(ui::motion::Preference::Allow, cx));
    // A fold no draw asks for is forgotten.
    let folds = fold::Folds::default();
    ui.update(|_, window, cx| {
        folds.begin();
        folds.progress(1, true, Moves::Always, window, cx);
        folds.progress(2, true, Moves::Always, window, cx);
        folds.end();
        assert_eq!(folds.len(), 2);
        folds.begin();
        assert_eq!(folds.progress(1, true, Moves::Always, window, cx), 1.);
        folds.end();
    });
    assert_eq!(folds.len(), 1);
}

#[gpui_kit::test]
fn a_reveal_asked_while_a_fold_moves_holds_until_it_rests(cx: &mut TestAppContext) {
    let mut ui = mount(cx);
    // The fold at the top closes, at rest.
    ui.update(|list, _, cx| {
        list.open = false;
        cx.notify();
    });
    ui.frame();
    ui.advance(Duration::from_secs(1));
    ui.frame();
    // It opens again, and an item far down is asked for on the same frame:
    // as the fold grows above it, the item stays at the bottom edge.
    ui.update(|list, _, cx| {
        list.open = true;
        list.state.reveal(901, px(16.));
        cx.notify();
    });
    ui.frame();
    let list = ui.frame().expect("list").bounds;
    let at_bottom = |ui: &mut Harness<List>| {
        let row = ui.frame().expect("list.row.901").bounds;
        (row.y + row.height - (list.y + list.height)).abs() < 0.5
    };
    for _ in 0..5 {
        ui.advance(Duration::from_millis(60));
        assert!(
            at_bottom(&mut ui),
            "the row stays in view as the fold grows"
        );
    }
    ui.advance(Duration::from_secs(1));
    assert!(at_bottom(&mut ui));
    // Once the folds rest, the list no longer holds it: the wheel moves it.
    let before = scrolled(&mut ui);
    ui.scroll("list", point(px(0.), px(200.)));
    ui.frame();
    assert!(scrolled(&mut ui) < before);
}
