//! What a menu holds and how the keyboard moves through it: data and rules,
//! tested without a window.
//!
//! One description of a menu ([`MenuItem`]) feeds every renderer (PRM-26):
//! actions, sections with an optional title, separators and submenus. A
//! level of a menu is drawn as [`Row`]s: section titles, rules and entries.
//! The keyboard reaches the entries that can be chosen, in order.

use gpui_kit::{App, SharedString, Window};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// What choosing an entry does.
pub type Select = Rc<dyn Fn(&mut Window, &mut App)>;

/// Type-ahead forgets what was typed after this pause. Not motion but input
/// timing: the reference leaves it to its framework, and a second is what
/// common menu frameworks wait.
pub const TYPEAHEAD_RESET: Duration = Duration::from_millis(1000);

/// One entry of a menu.
#[derive(Clone)]
pub enum MenuItem {
    Action(Action),
    /// Entries under an optional title. Two sections side by side are
    /// divided by a rule.
    Section(Section),
    Separator,
    Submenu(Submenu),
}

impl MenuItem {
    pub fn section(
        id: impl Into<SharedString>,
        title: Option<SharedString>,
        items: Vec<MenuItem>,
    ) -> Self {
        Self::Section(Section {
            id: id.into(),
            title,
            items,
        })
    }

    pub fn separator() -> Self {
        Self::Separator
    }
}

/// An entry that does something when chosen.
#[derive(Clone)]
pub struct Action {
    /// Part of the entry's automation id, unique in its menu.
    pub id: SharedString,
    pub title: SharedString,
    pub subtitle: Option<SharedString>,
    /// `Some` for an entry that can be on or off, with whether it is on.
    pub checked: Option<bool>,
    pub destructive: bool,
    /// Why the entry cannot be chosen now, when it cannot.
    pub disabled: Option<SharedString>,
    /// The chord of its command, as the command table writes it.
    pub shortcut: Option<SharedString>,
    /// The id of the command it runs, from the command table.
    pub command: Option<SharedString>,
    pub on_select: Option<Select>,
}

impl Action {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            checked: None,
            destructive: false,
            disabled: None,
            shortcut: None,
            command: None,
            on_select: None,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Makes the entry checkable, on or off.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    /// Shows the entry dimmed with `reason` under it; it cannot be chosen.
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.disabled = Some(reason.into());
        self
    }

    pub fn shortcut(mut self, shortcut: Option<SharedString>) -> Self {
        self.shortcut = shortcut;
        self
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn on_select(mut self, select: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(select));
        self
    }
}

impl From<Action> for MenuItem {
    fn from(action: Action) -> Self {
        Self::Action(action)
    }
}

#[derive(Clone)]
pub struct Section {
    pub id: SharedString,
    pub title: Option<SharedString>,
    pub items: Vec<MenuItem>,
}

/// An entry that opens another menu beside it.
#[derive(Clone)]
pub struct Submenu {
    pub id: SharedString,
    pub title: SharedString,
    pub subtitle: Option<SharedString>,
    /// Why it cannot open now; every entry under it is out of reach too.
    pub disabled: Option<SharedString>,
    pub items: Vec<MenuItem>,
}

impl Submenu {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        items: Vec<MenuItem>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            disabled: None,
            items,
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.disabled = Some(reason.into());
        self
    }
}

impl From<Submenu> for MenuItem {
    fn from(submenu: Submenu) -> Self {
        Self::Submenu(submenu)
    }
}

/// An entry as a level draws it.
#[derive(Clone)]
pub enum Entry {
    Action(Action),
    Submenu(Submenu),
}

impl Entry {
    pub fn id(&self) -> &SharedString {
        match self {
            Self::Action(action) => &action.id,
            Self::Submenu(submenu) => &submenu.id,
        }
    }

    pub fn title(&self) -> &SharedString {
        match self {
            Self::Action(action) => &action.title,
            Self::Submenu(submenu) => &submenu.title,
        }
    }

    /// Why it cannot be chosen, when it cannot.
    pub fn disabled(&self) -> Option<&SharedString> {
        match self {
            Self::Action(action) => action.disabled.as_ref(),
            Self::Submenu(submenu) => submenu.disabled.as_ref(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.disabled().is_none()
    }

    fn checked(&self) -> bool {
        matches!(self, Self::Action(action) if action.checked == Some(true))
    }
}

/// One row of a level, top to bottom.
#[derive(Clone)]
pub enum Row {
    /// A section's title.
    Label {
        id: SharedString,
        title: SharedString,
    },
    Rule,
    Entry(Entry),
}

/// The rows of one level: section titles, rules and entries. Two sections
/// side by side get a rule between them; rules never start or end a level,
/// nor follow one another.
pub fn rows(items: &[MenuItem]) -> Vec<Row> {
    let mut rows = Vec::new();
    push_rows(items, &mut rows);
    // Rules only divide.
    let mut tidy: Vec<Row> = Vec::with_capacity(rows.len());
    for row in rows {
        if matches!(row, Row::Rule) && matches!(tidy.last(), None | Some(Row::Rule)) {
            continue;
        }
        tidy.push(row);
    }
    if matches!(tidy.last(), Some(Row::Rule)) {
        tidy.pop();
    }
    tidy
}

fn push_rows(items: &[MenuItem], rows: &mut Vec<Row>) {
    let mut after_section = false;
    for item in items {
        match item {
            MenuItem::Section(section) => {
                if after_section {
                    rows.push(Row::Rule);
                }
                if let Some(title) = &section.title {
                    rows.push(Row::Label {
                        id: section.id.clone(),
                        title: title.clone(),
                    });
                }
                push_rows(&section.items, rows);
                after_section = true;
                continue;
            }
            MenuItem::Separator => rows.push(Row::Rule),
            MenuItem::Action(action) => rows.push(Row::Entry(Entry::Action(action.clone()))),
            MenuItem::Submenu(submenu) => rows.push(Row::Entry(Entry::Submenu(submenu.clone()))),
        }
        after_section = false;
    }
}

/// Whether a level keeps a column for check marks: it holds a checkable
/// entry, at most two sections deep (PRM-25), so every title lines up.
pub fn has_marks(items: &[MenuItem]) -> bool {
    fn within(items: &[MenuItem], depth: usize) -> bool {
        items.iter().any(|item| match item {
            MenuItem::Action(action) => action.checked.is_some(),
            MenuItem::Section(section) if depth < 2 => within(&section.items, depth + 1),
            _ => false,
        })
    }
    within(items, 0)
}

/// The entries of a level the keyboard reaches, in order.
pub fn reachable(rows: &[Row]) -> Vec<&Entry> {
    rows.iter()
        .filter_map(|row| match row {
            Row::Entry(entry) if entry.enabled() => Some(entry),
            _ => None,
        })
        .collect()
}

/// The entry with this id in a level, if it is there.
pub fn entry<'a>(rows: &'a [Row], id: &str) -> Option<&'a Entry> {
    rows.iter().find_map(|row| match row {
        Row::Entry(entry) if entry.id() == id => Some(entry),
        _ => None,
    })
}

/// Where the entry with this id is among a level's rows.
pub fn position(rows: &[Row], id: &str) -> Option<usize> {
    rows.iter()
        .position(|row| matches!(row, Row::Entry(entry) if entry.id() == id))
}

/// The items of the submenu that `path` opens, one submenu id per level.
pub fn items_at<'a>(items: &'a [MenuItem], path: &[SharedString]) -> Option<&'a [MenuItem]> {
    fn find<'a>(items: &'a [MenuItem], id: &str) -> Option<&'a Submenu> {
        items.iter().find_map(|item| match item {
            MenuItem::Submenu(submenu) if submenu.id == id => Some(submenu),
            MenuItem::Section(section) => find(&section.items, id),
            _ => None,
        })
    }
    let mut items = items;
    for id in path {
        items = &find(items, id)?.items;
    }
    Some(items)
}

/// A move of the highlight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Next,
    Previous,
    First,
    Last,
}

/// Where the highlight goes from `current` on a level. Next and Previous
/// wrap at both ends (CHP-17); with nothing highlighted they start from the
/// end they point away from.
pub fn step(rows: &[Row], current: Option<&str>, step: Step) -> Option<SharedString> {
    let entries = reachable(rows);
    let last = entries.len().checked_sub(1)?;
    let at = current.and_then(|id| entries.iter().position(|entry| entry.id() == id));
    let index = match (step, at) {
        (Step::First, _) | (Step::Next, None) => 0,
        (Step::Last, _) | (Step::Previous, None) => last,
        (Step::Next, Some(at)) => (at + 1) % entries.len(),
        (Step::Previous, Some(at)) => at.checked_sub(1).unwrap_or(last),
    };
    Some(entries[index].id().clone())
}

/// The highlight as a level opens: its checked entry, so a choice shows
/// where it is; otherwise the first entry when the keyboard opened it, and
/// nothing for the pointer.
pub fn initial(rows: &[Row], keyboard: bool) -> Option<SharedString> {
    let entries = reachable(rows);
    entries
        .iter()
        .find(|entry| entry.checked())
        .or_else(|| keyboard.then(|| entries.first()).flatten())
        .map(|entry| entry.id().clone())
}

/// The entry type-ahead finds for `typed`: the next title that starts with
/// it, from the highlighted entry on. Repeating one letter cycles through the
/// titles that start with it.
pub fn typeahead(rows: &[Row], current: Option<&str>, typed: &str) -> Option<SharedString> {
    let entries = reachable(rows);
    let typed = typed.to_lowercase();
    let mut letters = typed.chars();
    let first = letters.next()?;
    let repeated = letters.all(|letter| letter == first);
    let search = if repeated {
        first.to_string()
    } else {
        typed.clone()
    };
    let at = current.and_then(|id| entries.iter().position(|entry| entry.id() == id));
    // A repeated letter moves on; a longer word may stay where it matches.
    let start = match at {
        Some(at) if repeated => at + 1,
        Some(at) => at,
        None => 0,
    };
    (0..entries.len())
        .map(|offset| entries[(start + offset) % entries.len()])
        .find(|entry| entry.title().to_lowercase().starts_with(&search))
        .map(|entry| entry.id().clone())
}

/// What has been typed for type-ahead, forgotten after a pause.
#[derive(Clone, Debug, Default)]
pub struct Typed {
    text: String,
    last: Option<Instant>,
}

impl Typed {
    /// Adds `text` typed at `now` and returns everything typed since the
    /// last pause.
    pub fn push(&mut self, text: &str, now: Instant) -> &str {
        if self
            .last
            .is_some_and(|last| now.saturating_duration_since(last) >= TYPEAHEAD_RESET)
        {
            self.text.clear();
        }
        self.text.push_str(text);
        self.last = Some(now);
        &self.text
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(id: &'static str) -> MenuItem {
        Action::new(id, id).into()
    }

    fn ids(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| match row {
                Row::Label { title, .. } => format!("[{title}]"),
                Row::Rule => "-".into(),
                Row::Entry(entry) => entry.id().to_string(),
            })
            .collect()
    }

    fn models() -> Vec<MenuItem> {
        vec![
            MenuItem::section(
                "lab",
                Some("Lab".into()),
                vec![
                    Action::new("lab/fast", "Fast").checked(false).into(),
                    Action::new("lab/deep", "Deep").checked(true).into(),
                ],
            ),
            MenuItem::section(
                "zoo",
                Some("Zoo".into()),
                vec![
                    Action::new("zoo/dart", "Dart")
                        .checked(false)
                        .disabled("Offline")
                        .into(),
                    Action::new("zoo/deer", "Deer").checked(false).into(),
                ],
            ),
        ]
    }

    #[test]
    fn sections_get_titles_and_a_rule_between_them() {
        assert_eq!(
            ids(&rows(&models())),
            [
                "[Lab]", "lab/fast", "lab/deep", "-", "[Zoo]", "zoo/dart", "zoo/deer"
            ]
        );
        // A section after entries, or entries after it, takes no automatic rule.
        let mixed = vec![
            action("open"),
            MenuItem::section("more", None, vec![action("copy")]),
            action("close"),
        ];
        assert_eq!(ids(&rows(&mixed)), ["open", "copy", "close"]);
    }

    #[test]
    fn rules_only_divide() {
        let items = vec![
            MenuItem::separator(),
            action("a"),
            MenuItem::separator(),
            MenuItem::separator(),
            MenuItem::section("s", None, vec![action("b")]),
            MenuItem::section("t", None, vec![action("c")]),
            MenuItem::separator(),
        ];
        assert_eq!(ids(&rows(&items)), ["a", "-", "b", "-", "c"]);
    }

    #[test]
    fn a_check_column_is_kept_only_for_checkable_entries() {
        assert!(has_marks(&models()));
        assert!(!has_marks(&[action("a"), action("b")]));
        let deep = vec![MenuItem::section(
            "a",
            None,
            vec![MenuItem::section(
                "b",
                None,
                vec![MenuItem::section(
                    "c",
                    None,
                    vec![Action::new("x", "x").checked(true).into()],
                )],
            )],
        )];
        assert!(!has_marks(&deep), "deeper than two sections");
    }

    #[test]
    fn arrows_skip_what_cannot_be_chosen_and_wrap() {
        let rows = rows(&models());
        let at = |current: Option<&str>, by| step(&rows, current, by).unwrap().to_string();
        assert_eq!(at(None, Step::Next), "lab/fast");
        assert_eq!(at(None, Step::Previous), "zoo/deer");
        assert_eq!(
            at(Some("lab/deep"), Step::Next),
            "zoo/deer",
            "Dart is offline"
        );
        assert_eq!(at(Some("zoo/deer"), Step::Next), "lab/fast");
        assert_eq!(at(Some("lab/fast"), Step::Previous), "zoo/deer");
        assert_eq!(at(Some("zoo/deer"), Step::First), "lab/fast");
        assert_eq!(at(Some("lab/fast"), Step::Last), "zoo/deer");
        assert_eq!(step(&[], None, Step::Next), None);
    }

    #[test]
    fn a_level_opens_on_its_checked_entry_or_on_the_first_for_the_keyboard() {
        let rows = rows(&models());
        assert_eq!(initial(&rows, false).as_deref(), Some("lab/deep"));
        let plain = super::rows(&[action("a"), action("b")]);
        assert_eq!(initial(&plain, true).as_deref(), Some("a"));
        assert_eq!(initial(&plain, false), None);
    }

    #[test]
    fn typeahead_finds_titles_and_cycles_on_a_repeated_letter() {
        let rows = rows(&models());
        let find = |current: Option<&str>, typed: &str| {
            typeahead(&rows, current, typed).map(|id| id.to_string())
        };
        assert_eq!(find(None, "d").as_deref(), Some("lab/deep"));
        assert_eq!(find(Some("lab/deep"), "d").as_deref(), Some("zoo/deer"));
        assert_eq!(find(Some("zoo/deer"), "dd").as_deref(), Some("lab/deep"));
        assert_eq!(find(Some("lab/deep"), "DE").as_deref(), Some("lab/deep"));
        assert_eq!(find(None, "dee").as_deref(), Some("lab/deep"));
        assert_eq!(find(None, "da"), None, "Dart is offline");
        assert_eq!(find(None, "q"), None);
    }

    #[test]
    fn typed_text_is_forgotten_after_a_pause() {
        let t0 = Instant::now();
        let mut typed = Typed::default();
        assert_eq!(typed.push("d", t0), "d");
        assert_eq!(typed.push("e", t0 + Duration::from_millis(400)), "de");
        assert_eq!(typed.push("f", t0 + Duration::from_millis(1400)), "f");
        typed.clear();
        assert_eq!(typed.push("g", t0 + Duration::from_millis(1500)), "g");
    }

    #[test]
    fn a_path_of_submenu_ids_finds_their_items() {
        let items = vec![
            action("copy"),
            MenuItem::section(
                "more",
                None,
                vec![
                    Submenu::new(
                        "move",
                        "Move",
                        vec![Submenu::new("far", "Far", vec![action("mars")]).into()],
                    )
                    .into(),
                ],
            ),
        ];
        assert_eq!(items_at(&items, &[]).map(<[_]>::len), Some(2));
        let far = items_at(&items, &["move".into(), "far".into()]).unwrap();
        assert_eq!(ids(&rows(far)), ["mars"]);
        assert!(items_at(&items, &["gone".into()]).is_none());
    }
}
