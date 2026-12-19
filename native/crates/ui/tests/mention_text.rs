//! A sent message's file references as links (CMP-39, F-088), driven as a
//! person drives them: anatomy and ids, hover, a press, a click, lines and
//! wrapping; and the slash list's rows when it lists files.

use gpui_kit::component::input::TextareaState;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, IntoElement, MouseButton, Render, SharedString, TestAppContext};
use gpui_kit::{Window, div, px};
use std::cell::RefCell;
use std::rc::Rc;
use ui::automation::{Node, Role};
use ui::testkit::{Harness, Options};
use ui::{
    ActiveTheme as _, ComposerCard, ComposerCardState, MentionRun, MentionText, SlashList,
    SlashListState, SlashRow,
};

const TEXT: &str = "probe.message";

fn text(words: &str) -> MentionRun {
    MentionRun::Text(words.to_string().into())
}

fn link(path: &str) -> MentionRun {
    MentionRun::Link {
        written: format!("@{path}").into(),
        key: path.to_string().into(),
    }
}

struct Probe {
    runs: Vec<MentionRun>,
    width: f32,
    opened: Rc<RefCell<Vec<SharedString>>>,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let opened = self.opened.clone();
        div()
            .size_full()
            .p(px(20.))
            .bg(cx.theme().colors.surface)
            .text_color(cx.theme().colors.text)
            .child(
                div().w(px(self.width)).child(
                    MentionText::new(TEXT, self.runs.clone())
                        .command("mention.open")
                        .on_open(move |key, _, _| opened.borrow_mut().push(key.clone())),
                ),
            )
    }
}

fn probe(
    cx: &TestAppContext,
    runs: Vec<MentionRun>,
    width: f32,
) -> (Harness<Probe>, Rc<RefCell<Vec<SharedString>>>) {
    let opened: Rc<RefCell<Vec<SharedString>>> = Rc::default();
    let shared = opened.clone();
    let mut ui = Harness::mount(cx, Options::new(700., 400.), move |_, cx| {
        cx.new(|_| Probe {
            runs,
            width,
            opened: shared,
        })
    });
    ui.frame();
    (ui, opened)
}

#[gpui_kit::test]
fn a_reference_is_a_link_named_by_its_path(cx: &mut TestAppContext) {
    let (mut ui, _) = probe(
        cx,
        vec![
            text("Read "),
            link("src/main.rs"),
            text(" then "),
            link("docs/guide.md"),
            text(" and "),
            link("src/main.rs"),
            text(" again."),
        ],
        600.,
    );
    let tree = ui.frame();
    let links: Vec<_> = tree
        .nodes
        .iter()
        .filter(|node| node.role == Role::Link)
        .map(|node| (node.id.to_string(), node.label.to_string()))
        .collect();
    assert_eq!(
        links,
        [
            (
                format!("{TEXT}.link.src/main.rs"),
                "src/main.rs".to_string()
            ),
            (
                format!("{TEXT}.link.docs/guide.md"),
                "docs/guide.md".to_string()
            ),
            // The same file again takes the next number.
            (
                format!("{TEXT}.link.src/main.rs.2"),
                "src/main.rs".to_string()
            ),
        ]
    );
    let main = tree.expect(&format!("{TEXT}.link.src/main.rs"));
    assert_eq!(main.command.as_deref(), Some("mention.open"));
    // On one line, in reading order.
    let guide = tree.expect(&format!("{TEXT}.link.docs/guide.md"));
    assert_eq!(main.bounds.y, guide.bounds.y);
    assert!(main.bounds.x < guide.bounds.x);
}

#[gpui_kit::test]
fn hover_and_press_show_and_a_click_opens_the_path(cx: &mut TestAppContext) {
    let (mut ui, opened) = probe(cx, vec![text("See "), link("src/main.rs")], 600.);
    let id = format!("{TEXT}.link.src/main.rs");
    assert!(!ui.find(&id).states.hovered);
    ui.hover(id.as_str());
    ui.frame();
    assert!(ui.find(&id).states.hovered);
    ui.mouse_down(id.as_str(), MouseButton::Left);
    ui.frame();
    assert!(ui.find(&id).states.pressed);
    ui.mouse_up(id.as_str(), MouseButton::Left);
    ui.frame();
    assert!(!ui.find(&id).states.pressed);
    assert_eq!(&*opened.borrow(), &[SharedString::from("src/main.rs")]);
    ui.click(id.as_str());
    assert_eq!(opened.borrow().len(), 2);
}

#[gpui_kit::test]
fn line_breaks_start_new_lines_and_long_text_wraps_between_words(cx: &mut TestAppContext) {
    let words = "one two three four five six seven eight nine ten eleven twelve ";
    let (mut ui, _) = probe(
        cx,
        vec![
            text("first\n\n"),
            link("a.md"),
            text(&format!(" {words}{words}")),
            link("b.md"),
        ],
        200.,
    );
    let tree = ui.frame();
    let a = tree.expect(&format!("{TEXT}.link.a.md"));
    let b = tree.expect(&format!("{TEXT}.link.b.md"));
    // `a.md` is on the third line: the empty second line kept its height.
    assert!(a.bounds.y > 0.);
    assert!(b.bounds.y > a.bounds.y, "the words wrapped onto more lines");
    // Never wider than the text's box.
    for node in [&a, &b] {
        assert!(node.bounds.x + node.bounds.width <= 20. + 200. + 0.5);
    }
}

/// A composer card whose slash list lists files, as `@` shows them.
struct Files {
    text: Entity<TextareaState>,
    card: ComposerCardState,
    list: SlashListState,
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = vec![
            SlashRow::new("main.rs", Some("src".into()))
                .keyed("src/main.rs")
                .sigil(""),
            SlashRow::new("README.md", None)
                .keyed("README.md")
                .sigil(""),
        ];
        let list = SlashList::new("probe.card.mention", &self.list)
            .named("Files")
            .command("mention.choose")
            .rows(rows, 0);
        let card = ComposerCard::new("probe.card", "Composer", &self.card)
            .text(
                &self.text,
                Node::new("probe.card.input", Role::TextField, "Message"),
            )
            .above(list);
        div()
            .size_full()
            .p(px(40.))
            .bg(cx.theme().colors.surface)
            .child(div().w(px(560.)).child(card))
    }
}

#[gpui_kit::test]
fn the_slash_list_lists_files_by_their_paths(cx: &mut TestAppContext) {
    let mut ui = Harness::mount(cx, Options::new(700., 600.), |window, cx| {
        let text = cx.new(|cx| TextareaState::new(window, cx));
        cx.new(|_| Files {
            text,
            card: ComposerCardState::new(),
            list: SlashListState::new(),
        })
    });
    let tree = ui.frame();
    let list = tree.expect("probe.card.mention");
    assert_eq!((list.role, &*list.label), (Role::List, "Files"));
    assert_eq!(list.value.as_deref(), Some("src/main.rs"));
    let main = tree.expect("probe.card.mention.item.src/main.rs");
    assert_eq!(&*main.label, "src/main.rs");
    assert_eq!(main.description.as_deref(), Some("src"));
    assert!(main.states.selected);
    let readme = tree.expect("probe.card.mention.item.README.md");
    assert_eq!(&*readme.label, "README.md");
    assert_eq!(readme.description, None);
    // The commands' rows are unchanged: `/` and the name.
    let command = SlashRow::new("review", None);
    assert_eq!(command.label(), "/review");
    assert_eq!(command.shown(), "/review");
    assert_eq!(command.id_key(), "review");
}
