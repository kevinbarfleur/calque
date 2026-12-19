//! The store: its file format, its writes, and when it writes.

use super::disk::Disk;
use super::document::{Document, Origin, VERSION};
use super::{Checked, Declared, Key, UiState, WRITE_DELAY};
use gpui_kit::{AppContext as _, Context, TestAppContext};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A count from 0 to 10; larger counts are refused.
const COUNT: Key<u32> = Key::new("count", || 0).repaired(|count| (count <= 10).then_some(count));
const NAME: Key<String> = Key::new("name", || "none".into());
const KEYS: &[&dyn Declared] = &[&COUNT, &NAME];

fn file(directory: &tempfile::TempDir) -> PathBuf {
    directory.path().join("profile").join("window.json")
}

fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn parse(text: &str) -> (Document, Origin) {
    Document::parse(Some(text))
}

// The file format.

#[test]
fn a_missing_file_gives_the_defaults() {
    assert_eq!(
        Document::parse(None),
        (Document::default(), Origin::Missing)
    );
}

#[test]
fn the_layout_of_the_first_builds_is_migrated_whole() {
    let (document, origin) =
        parse(r#"{"panes":["a",null],"focused":1,"split_ratio":0.4,"sidebar_width":300}"#);
    assert_eq!(origin, Origin::Migrated { from: 1 });
    assert_eq!(document.version, VERSION);
    assert_eq!(
        Value::Object(document.keys),
        json!({"panes":["a",null],"focused":1,"split_ratio":0.4,"sidebar_width":300})
    );
}

#[test]
fn a_file_of_this_version_reads_as_it_was_written() {
    let (document, _) = parse(r#"{"panes":["a"],"count":3}"#);
    let text = String::from_utf8(document.to_text()).unwrap();
    assert_eq!(read_value(&text)["version"], json!(VERSION));
    assert_eq!(parse(&text), (document, Origin::Current));
}

fn read_value(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_file_from_a_newer_build_keeps_its_version_and_its_keys() {
    let (document, origin) = parse(r#"{"version":9,"count":3,"later":{"kept":true}}"#);
    assert_eq!(origin, Origin::Newer { version: 9 });
    assert_eq!(document.version, 9);
    let written = read_value(&String::from_utf8(document.to_text()).unwrap());
    assert_eq!(
        written,
        json!({"version":9,"count":3,"later":{"kept":true}})
    );
}

#[test]
fn text_that_is_not_the_store_is_damaged() {
    for text in [
        "{ not json",
        "",
        "[1, 2]",
        "\"window\"",
        "null",
        r#"{"version":"2"}"#,
        r#"{"version":0}"#,
        r#"{"version":-1}"#,
        r#"{"version":1.5}"#,
    ] {
        let (document, origin) = parse(text);
        assert!(matches!(origin, Origin::Damaged(_)), "{text}: {origin:?}");
        assert_eq!(document, Document::default(), "{text}");
    }
}

// Keys.

#[test]
fn a_key_reads_its_default_for_a_missing_wrong_or_refused_entry() {
    assert_eq!(COUNT.read(None), 0);
    assert_eq!(COUNT.read(Some(&json!(4))), 4);
    assert_eq!(COUNT.read(Some(&json!("four"))), 0);
    assert_eq!(COUNT.read(Some(&json!(11))), 0, "refused by its repair");
    assert_eq!(COUNT.check(&json!(11)), Checked::Refused);
    assert_eq!(COUNT.check(&json!("four")), Checked::Refused);
    assert_eq!(COUNT.check(&json!(4)), Checked::Sound);
}

#[test]
fn a_value_brought_into_range_is_repaired_and_the_same_value_is_sound() {
    const SHARE: Key<f32> =
        Key::new("share", || 0.5).repaired(|share| share.is_finite().then(|| share.clamp(0., 1.)));
    assert_eq!(SHARE.read(Some(&json!(3))), 1.);
    assert_eq!(SHARE.check(&json!(3)), Checked::Repaired(json!(1.0)));
    // A whole number written for a fraction is the same value, not a repair.
    assert_eq!(SHARE.check(&json!(1)), Checked::Sound);
    assert_eq!(SHARE.check(&json!(0.25)), Checked::Sound);
}

// The disk.

#[test]
fn a_write_replaces_the_file_whole_and_leaves_nothing_beside_it() {
    let directory = tempfile::tempdir().unwrap();
    let path = file(&directory);
    let disk = Disk::new(&path);
    disk.write(1, b"{\"a\":1}").unwrap();
    disk.write(2, b"{\"a\":2}").unwrap();
    assert_eq!(read(&path), json!({"a": 2}));
    let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["window.json"]);
}

#[test]
fn an_older_revision_never_replaces_a_newer_one() {
    // The flush at quit wrote revision 7; a background write of revision 5
    // that finishes afterwards must not put the older state back.
    let directory = tempfile::tempdir().unwrap();
    let path = file(&directory);
    let disk = Disk::new(&path);
    disk.write(7, b"{\"a\":7}").unwrap();
    disk.write(5, b"{\"a\":5}").unwrap();
    disk.write(7, b"{\"a\":\"again\"}").unwrap();
    assert_eq!(read(&path), json!({"a": 7}));
}

#[test]
fn a_failed_write_leaves_the_previous_file_whole() {
    let directory = tempfile::tempdir().unwrap();
    let path = file(&directory);
    let disk = Disk::new(&path);
    disk.write(1, b"{\"a\":1}").unwrap();
    // Something in the way of the temporary file: the write cannot start.
    std::fs::create_dir(path.with_file_name("window.json.tmp")).unwrap();
    assert!(disk.write(2, b"{\"a\":2}").is_err());
    assert_eq!(read(&path), json!({"a": 1}));
    // Once the way is clear, the same revision goes through.
    std::fs::remove_dir(path.with_file_name("window.json.tmp")).unwrap();
    disk.write(2, b"{\"a\":2}").unwrap();
    assert_eq!(read(&path), json!({"a": 2}));
}

// Opening the store.

#[test]
fn a_damaged_file_is_set_aside_and_replaced() {
    let directory = tempfile::tempdir().unwrap();
    let path = file(&directory);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{ not json").unwrap();

    let state = UiState::open(&path, KEYS);
    assert!(state.entries().is_empty());
    assert!(state.dirty(), "a sound file replaces it soon");
    assert!(!path.exists());
    assert_eq!(
        std::fs::read_to_string(path.with_file_name("window.json.damaged")).unwrap(),
        "{ not json"
    );
}

#[test]
fn values_out_of_range_are_repaired_when_the_file_is_read() {
    let directory = tempfile::tempdir().unwrap();
    let path = file(&directory);
    Disk::new(&path)
        .write(
            1,
            br#"{"version":2,"count":99,"name":"kept","unknown":[1]}"#,
        )
        .unwrap();
    let state = UiState::open(&path, KEYS);
    assert_eq!(
        Value::Object(state.entries().clone()),
        json!({"name":"kept","unknown":[1]}),
        "the refused count is dropped, the others kept"
    );
    assert!(state.dirty());
}

#[test]
fn a_sound_file_is_not_written_again_at_launch() {
    let directory = tempfile::tempdir().unwrap();
    let path = file(&directory);
    Disk::new(&path)
        .write(1, br#"{"version":2,"count":3,"name":"atlas"}"#)
        .unwrap();
    let state = UiState::open(&path, KEYS);
    assert!(!state.dirty());
    assert_eq!(
        Value::Object(state.entries().clone()),
        json!({"count":3,"name":"atlas"})
    );
}

#[test]
fn a_file_that_cannot_be_read_is_never_written() {
    let directory = tempfile::tempdir().unwrap();
    let path = file(&directory);
    // A directory where the file should be: reading it fails, and the store
    // must neither write over it nor fail the launch.
    std::fs::create_dir_all(&path).unwrap();
    let state = UiState::open(&path, KEYS);
    assert!(state.disk.is_none());
    assert!(!state.dirty());
}

// When the store writes.

fn install(cx: &mut TestAppContext, path: &Path) {
    let state = UiState::open(path, KEYS);
    cx.update(|cx| super::install(state, cx));
    forget_at_the_end(cx);
}

/// The end of a test quits the application, which flushes the store, once
/// the temporary profile is gone; the store goes back to memory first, so
/// nothing recreates the profile.
pub fn forget_at_the_end(cx: &mut TestAppContext) {
    let app = cx.clone();
    cx.on_quit(move || app.update(|cx| super::install(UiState::default(), cx)));
}

fn set<T>(cx: &mut TestAppContext, key: &Key<T>, value: T)
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    cx.update(|cx| super::set(key, value, cx));
    cx.run_until_parked();
}

fn advance(cx: &mut TestAppContext, duration: Duration) {
    cx.executor().advance_clock(duration);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn changes_are_written_together_once_the_delay_ends(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let path = file(&directory);
    install(cx, &path);

    set(cx, &COUNT, 1);
    advance(cx, Duration::from_millis(100));
    set(cx, &NAME, "atlas".into());
    assert!(!path.exists(), "nothing is written while changes gather");
    advance(cx, WRITE_DELAY - Duration::from_millis(101));
    assert!(!path.exists());
    advance(cx, Duration::from_millis(1));
    assert_eq!(
        read(&path),
        json!({"version": VERSION, "count": 1, "name": "atlas"})
    );
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();

    // Setting a value it already has changes nothing and writes nothing.
    set(cx, &COUNT, 1);
    advance(cx, WRITE_DELAY * 4);
    assert_eq!(
        std::fs::metadata(&path).unwrap().modified().unwrap(),
        modified
    );
    assert_eq!(cx.update(|cx| super::get(&COUNT, cx)), 1);
}

#[gpui_kit::test]
fn a_flush_writes_at_once(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let path = file(&directory);
    install(cx, &path);
    set(cx, &COUNT, 2);
    assert!(!path.exists());

    cx.update(super::flush);
    assert_eq!(read(&path)["count"], json!(2));
    // The writer that was waiting finds nothing left to do.
    std::fs::remove_file(&path).unwrap();
    advance(cx, WRITE_DELAY * 2);
    assert!(!path.exists());
}

#[gpui_kit::test]
fn quitting_and_closing_a_window_write_what_waits(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let path = file(&directory);
    // Without `forget_at_the_end`: this test quits while the profile exists.
    let state = UiState::open(&path, KEYS);
    cx.update(|cx| super::install(state, cx));
    let window: gpui_kit::AnyWindowHandle = cx.add_window(|_, _| Blank).into();

    set(cx, &COUNT, 3);
    cx.update(|cx| window.update(cx, |_, window, _| window.remove_window()))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        read(&path)["count"],
        json!(3),
        "written as the window closed"
    );

    set(cx, &COUNT, 4);
    cx.quit();
    assert_eq!(
        read(&path)["count"],
        json!(4),
        "written as the application quit"
    );
}

#[gpui_kit::test]
fn losing_the_focus_writes_without_waiting(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let path = file(&directory);
    install(cx, &path);
    set(cx, &COUNT, 5);
    cx.update(super::save_now);
    cx.run_until_parked();
    assert_eq!(read(&path)["count"], json!(5));
}

#[gpui_kit::test]
fn a_failed_write_is_tried_again_with_the_next_change(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let path = file(&directory);
    install(cx, &path);
    let blocker = path.with_file_name("window.json.tmp");
    std::fs::create_dir_all(&blocker).unwrap();

    set(cx, &COUNT, 6);
    advance(cx, WRITE_DELAY);
    assert!(!path.exists(), "the write failed");
    assert!(cx.update(|cx| cx.global::<UiState>().dirty()));

    std::fs::remove_dir(&blocker).unwrap();
    set(cx, &NAME, "later".into());
    advance(cx, WRITE_DELAY);
    assert_eq!(
        read(&path),
        json!({"version": VERSION, "count": 6, "name": "later"}),
        "the failed change went with the next one"
    );
}

#[gpui_kit::test]
fn a_store_without_a_profile_writes_nothing(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    cx.update(|cx| super::install(UiState::default(), cx));
    set(cx, &COUNT, 7);
    advance(cx, WRITE_DELAY * 2);
    cx.update(super::flush);
    assert_eq!(cx.update(|cx| super::get(&COUNT, cx)), 7);
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 0);
}

#[gpui_kit::test]
fn a_reset_forgets_every_key(cx: &mut TestAppContext) {
    let directory = tempfile::tempdir().unwrap();
    let path = file(&directory);
    install(cx, &path);
    set(cx, &COUNT, 8);
    set(cx, &NAME, "atlas".into());
    cx.update(super::reset);
    assert_eq!(cx.update(|cx| super::get(&COUNT, cx)), 0);
    assert_eq!(cx.update(|cx| super::get(&NAME, cx)), "none");
    advance(cx, WRITE_DELAY);
    assert_eq!(read(&path), json!({"version": VERSION}));
}

/// A window's content that draws nothing.
struct Blank;

impl gpui_kit::Render for Blank {
    fn render(
        &mut self,
        _: &mut gpui_kit::Window,
        _: &mut Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        gpui_kit::div()
    }
}

/// A view that follows one key.
struct Follower {
    heard: Vec<u32>,
    _subscription: gpui_kit::Subscription,
}

impl Follower {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            heard: Vec::new(),
            _subscription: super::observe(&COUNT, cx, |this, count, _| this.heard.push(count)),
        }
    }
}

#[gpui_kit::test]
fn an_observer_hears_its_own_key_only(cx: &mut TestAppContext) {
    cx.update(|cx| super::install(UiState::default(), cx));
    let follower = cx.new(Follower::new);
    cx.run_until_parked();

    set(cx, &NAME, "atlas".into());
    set(cx, &COUNT, 4);
    set(cx, &COUNT, 4);
    set(cx, &NAME, "site".into());
    set(cx, &COUNT, 9);
    assert_eq!(
        follower.read_with(cx, |follower, _| follower.heard.clone()),
        [4, 9]
    );
}
