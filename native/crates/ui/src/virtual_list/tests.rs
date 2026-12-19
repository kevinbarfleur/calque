use super::*;

/// The kinds of a test column: a header and two row heights.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Test {
    Header,
    Row,
    Child,
}

impl Kind for Test {
    fn height(&self) -> Pixels {
        match self {
            Test::Header => px(32.),
            Test::Row => px(38.),
            Test::Child => px(28.),
        }
    }
}

type Column = Content<u32, Test, &'static str>;

fn close(a: Pixels, b: f32) -> bool {
    (a.as_f32() - b).abs() < 1e-3
}

/// A header, then `rows` rows keyed from 0.
fn flat(rows: u32) -> Column {
    let mut content = Column::new();
    content.item(Test::Header);
    for key in 0..rows {
        content.keyed(key, Test::Row);
    }
    content
}

#[test]
fn items_lie_one_under_the_other_at_their_kinds_height() {
    let mut content = Column::new();
    content.item(Test::Header);
    content.keyed(1, Test::Row);
    content.keyed(2, Test::Child);
    content.keyed(3, Test::Row);
    let layout = Layout::of(&content);
    let tops: Vec<f32> = (0..4)
        .map(|at| layout.place(at).unwrap().top.as_f32())
        .collect();
    assert_eq!(tops, [0., 32., 70., 98.]);
    assert_eq!(layout.height(), px(136.));
    assert_eq!(content.items(), 4);
}

#[test]
fn only_the_band_is_drawn() {
    let content = flat(1000);
    let layout = Layout::of(&content);
    assert_eq!(layout.height(), px(32. + 38. * 1000.));
    // A band of 400 px from 3,800 px down: rows 99 to 109.
    let drawn = layout.drawn(&content, (px(3800.), px(4200.)), &[]);
    let rows: Vec<usize> = (0..drawn.len()).filter(|at| drawn[*at]).collect();
    // Entry 0 is the header: row k is entry k + 1.
    assert_eq!(rows.first(), Some(&(99 + 1)));
    assert_eq!(rows.last(), Some(&(109 + 1)));
    assert_eq!(rows.len(), 11);
}

#[test]
fn a_kept_item_is_drawn_out_of_the_band() {
    let content = flat(100);
    let layout = Layout::of(&content);
    let drawn = layout.drawn(&content, (px(0.), px(200.)), &[90]);
    assert!(drawn[90], "the kept item");
    assert!(!drawn[89] && !drawn[91]);
    assert_eq!(drawn.iter().filter(|drawn| **drawn).count(), 6 + 1);
}

#[test]
fn a_folding_group_is_its_share_of_what_it_holds() {
    let mut content = Column::new();
    content.item(Test::Header);
    content.group("body", 0.5);
    for key in 0..4 {
        content.keyed(key, Test::Row);
    }
    content.end();
    content.keyed(9, Test::Row);
    let layout = Layout::of(&content);
    let body = layout.place(1).unwrap();
    assert_eq!(body.top, px(32.));
    assert!(close(body.height, 76.), "half of 152 px: {:?}", body.height);
    // The row after it glides with it.
    let after = layout.place(6).unwrap();
    assert!(close(after.top, 108.));
    assert!(close(layout.height(), 146.));
    // The rows inside keep their places; those past the moving bottom are
    // cut away, the one across it is cut at it.
    assert_eq!(layout.place(3).unwrap().top, px(70.));
    assert!(layout.place(3).unwrap().shows());
    assert!(close(layout.place(3).unwrap().clip, 108.));
    assert!(!layout.place(4).unwrap().shows());
    assert!(!layout.place(5).unwrap().shows());
    // The rows that show are built, the one across the moving bottom cut;
    // those it hides are not.
    let drawn = layout.drawn(&content, (px(0.), px(1000.)), &[]);
    assert_eq!(drawn, [true, true, true, true, false, false, true]);
    // Out of the band, none is.
    let drawn = layout.drawn(&content, (px(0.), px(60.)), &[]);
    assert_eq!(drawn, [true, true, true, false, false, false, false]);
}

#[test]
fn nested_folds_multiply_and_clip_from_the_outside() {
    let mut content = Column::new();
    content.group("project", 1.);
    content.item(Test::Header);
    content.group("branch", 0.25);
    content.keyed(1, Test::Child);
    content.keyed(2, Test::Child);
    content.keyed(3, Test::Child);
    content.keyed(4, Test::Child);
    content.end();
    content.keyed(5, Test::Row);
    content.end();
    let layout = Layout::of(&content);
    // The branch shows a quarter of 112 px: 28 px, so only its first row.
    let branch = layout.place(2).unwrap();
    assert!(close(branch.height, 28.));
    assert!(layout.place(3).unwrap().shows());
    assert!(!layout.place(4).unwrap().shows());
    // The project holds its header, the branch's share and its last row.
    assert!(close(layout.place(0).unwrap().height, 32. + 28. + 38.));
    assert!(close(layout.place(7).unwrap().top, 60.));
}

#[test]
fn a_group_folded_to_nothing_builds_nothing() {
    let mut content = Column::new();
    content.group("body", 0.);
    content.keyed(1, Test::Row);
    content.end();
    content.keyed(2, Test::Row);
    let layout = Layout::of(&content);
    assert_eq!(layout.place(0).unwrap().height, px(0.));
    assert_eq!(layout.place(2).unwrap().top, px(0.));
    // Nothing of it shows (a fold that opens from nothing, or has just
    // closed): nothing of it is built, until a sliver shows.
    let drawn = layout.drawn(&content, (px(0.), px(500.)), &[]);
    assert_eq!(drawn, [false, false, true]);
}

#[test]
fn a_group_is_drawn_when_any_of_it_is() {
    let mut content = Column::new();
    content.group("a", 1.);
    for key in 0..50 {
        content.keyed(key, Test::Row);
    }
    content.end();
    content.group("b", 1.);
    for key in 50..100 {
        content.keyed(key, Test::Row);
    }
    content.end();
    let layout = Layout::of(&content);
    // Only the second group shows in this band.
    let drawn = layout.drawn(&content, (px(38. * 60.), px(38. * 62.)), &[]);
    assert!(!drawn[0], "the first group");
    assert!(drawn[51], "the second group");
    // A kept item of the first group draws it too.
    let drawn = layout.drawn(&content, (px(38. * 60.), px(38. * 62.)), &[3]);
    assert!(drawn[0] && drawn[3]);
}

#[test]
fn an_unclosed_group_holds_the_rest() {
    let mut content = Column::new();
    content.group("rest", 0.5);
    content.keyed(1, Test::Row);
    content.keyed(2, Test::Row);
    let layout = Layout::of(&content);
    assert!(close(layout.height(), 38.));
}

#[test]
fn reveal_brings_an_item_into_view() {
    let inset = px(16.);
    let view = (px(100.), px(500.));
    // In view: nothing moves.
    assert_eq!(
        reveal_offset(px(-200.), (px(200.), px(238.)), view, inset),
        px(-200.)
    );
    // Below: it comes to the bottom edge.
    assert_eq!(
        reveal_offset(px(-200.), (px(600.), px(638.)), view, inset),
        px(-338.)
    );
    // Above, far down the column: it comes under the inset.
    assert_eq!(
        reveal_offset(px(-2000.), (px(50.), px(88.)), view, inset),
        px(-1934.)
    );
    // Above, but whole in view with the list at its top: back to the top.
    assert_eq!(
        reveal_offset(px(-100.), (px(50.), px(88.)), view, inset),
        px(0.)
    );
    // Taller than the view from below: its top comes under the inset.
    assert_eq!(
        reveal_offset(px(0.), (px(400.), px(1000.)), view, inset),
        px(-284.)
    );
}

#[test]
fn a_fold_over_many_items_builds_the_thickest_slivers_only() {
    // A thousand rows open from almost nothing: each shows 0.38 px, and a
    // band of 380 px would hold all of them as slivers.
    let mut content = Column::new();
    content.item(Test::Header);
    for key in 0..1000 {
        content.group("unit", 0.01);
        content.keyed(key, Test::Row);
        content.end();
    }
    let layout = Layout::of(&content);
    let band = (px(0.), px(380.));
    let drawn = layout.drawn(&content, band, &[]);
    let rows = drawn.iter().filter(|drawn| **drawn).count();
    // Three bands' worth of the shortest kind here, the 32 px header: 12 x
    // 3 items, the groups around them aside.
    let budget = (380f32 / 32.).ceil() as usize * SLIVERS;
    let items = (0..content.entries.len())
        .filter(|at| drawn[*at] && matches!(content.entries[*at], Entry::Item { .. }))
        .count();
    assert_eq!(items, budget, "{rows} entries drawn");
    // The header, whole, is among them.
    assert!(drawn[0]);
}
