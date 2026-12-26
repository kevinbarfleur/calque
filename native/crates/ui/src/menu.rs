//! A menu: entries that open from a trigger, or under the pointer (PRM-24,
//! PRM-25, PRM-26, SH-46, ROW-34, CMP-42).
//!
//! # Anatomy
//!
//! A surface drawn by the [overlay host](crate::overlay): the overlay fill, a
//! hairline edge and the popover shadow, radius 10, padding 4, 6 px from its
//! anchor, at least 180 px wide ([`tokens::menu`]). Its rows, top to bottom:
//!
//! - Entry: 28 px for one line (5 px above and below a 13/18 title, 10 px at
//!   the sides), radius 6. Before the title, a 14 px column holding a 12 px
//!   check on a 1.75 px line when the menu has checkable entries; the left
//!   padding then drops to 6 px so the titles line up. Under the title, an
//!   optional 11/14 subtitle. At the end, the shortcut of its command, or a
//!   10 px chevron for a submenu, at least 12 px from the title.
//! - Section title: 11/14 text in the tertiary colour, over the titles.
//! - Rule: a hairline with 4 by 6 px of margin, where a separator is and
//!   between two sections.
//!
//! The body scrolls past its height cap (420 px, or half the window less
//! 24 px if that is less, or less when the owner asks), with a fade on each
//! edge that has more to show (PRM-24, PRM-64).
//!
//! A menu with a long list can open with a search field over its body
//! ([`Menu::search`], F-080): a compact search field 4 px in from the
//! surface's edges, then a hairline. The owner filters its entries by the
//! field's text; the menu highlights the first entry that is left once the
//! text changes, and says so when nothing is ("No matches", or the owner's
//! words), as a status line in the body.
//!
//! # States
//!
//! One entry per level is highlighted, by the pointer or the keyboard, with
//! the ghost hover fill on the system's timing. An entry can also be
//! pressed, checked, disabled (dimmed, its reason as its subtitle),
//! destructive (danger text) and expanded while its submenu shows. The
//! highlight is a menu's keyboard focus indicator: no separate ring is drawn.
//!
//! # Keys
//!
//! Down and Up move the highlight and wrap; Home, End, Page Up and Page Down
//! jump to the ends; typing a title's first letters finds it; Enter and
//! Space choose; Right opens a submenu and Left closes it; Escape closes the
//! innermost level; Tab closes the menu and moves the keyboard on. The keys
//! are bound in the menu's own key context, so they win over its owner's,
//! such as the composer's Enter.
//!
//! With a search field, the field has the keyboard: typing goes into it
//! (no type-ahead), Down, Up, Page Up and Page Down still move the
//! highlight, Home and End move the caret, Enter chooses the highlighted
//! entry, Escape empties the field and then closes the menu, and Tab closes
//! it.
//!
//! # Focus
//!
//! Opening gives the menu the keyboard; closing gives it back to the
//! trigger, found by its automation id, or to what had it before.
//!
//! # Motion
//!
//! As the [overlay host](crate::overlay) says: a 120 ms fade with 4 px of
//! travel toward the anchor, and a glide with a crossfade when the owner
//! switches it to another content while it shows. Submenus arrive the same
//! way and leave at once.
//!
//! # Automation
//!
//! The surface is a `menu` node with the id the owner gives, its value the
//! edges of its body that have more to show (`none`, `before`, `after` or
//! `both`: the scroll cue), its entries `menu-item` nodes
//! `<id>.item.<entry>`, its section titles `heading` nodes
//! `<id>.section.<section>`, its search field a `text-field` node
//! `<id>.search` and the line that says nothing matches a `status` node
//! `<id>.empty`, and a submenu a `menu` node `<id>.submenu.<entry>`. An entry reports hovered (highlighted by the
//! pointer), focused (highlighted), focus-visible (highlighted by the
//! keyboard), pressed, checked, expanded, disabled with its reason as its
//! description, and its command. A leaving menu has no nodes: it can no
//! longer be acted on.
//!
//! # Use
//!
//! The owner controls the menu: it says when it is open and closes it from
//! [`Menu::on_close`]. While closed it may describe nothing, since the menu
//! keeps what it last showed for its exit.

mod context;
pub mod model;
#[cfg(test)]
mod tests;

pub use context::ContextArea;
pub use model::{Action, MenuItem, Section, Submenu};

use crate::automation::{Automation as _, Node, Role};
use crate::icon::{Glyph, IconName};
use crate::interaction::{Fill, Interaction, child_id, tracker};
use crate::motion::{Appearance, presence};
use crate::overlay::stage::{Change, Stage, appear, give_back};
use crate::overlay::{self, Anchor, Dismiss, Layer, Overlay, Placement, Side, Slot, Surface};
use crate::text_field::{FieldSize, TextField};
use crate::theme::{ActiveTheme as _, Colors, Elevate as _, Elevation, Status};
use crate::tokens::{self, ControlSize, glyph, radius, space, stroke, text};
use gpui_kit::component::input::{
    IndentInline, InputState, MoveDown, MovePageDown, MovePageUp, MoveUp, OutdentInline,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, KeyBinding, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement as _, Pixels,
    Point, RenderOnce, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, accesskit, actions, div, linear_color_stop, linear_gradient, px,
};
use model::{Entry, Row, Step, Typed};
use std::cell::Cell;
use std::rc::Rc;

/// The key context of an open menu.
pub const CONTEXT: &str = "OverlayMenu";
/// The key context of an open menu with a search field: Space types, and
/// Home and End are the caret's.
pub const SEARCH_CONTEXT: &str = "OverlayMenuSearch";

/// How far a body's edge fades where it has more to show.
const FADE: Pixels = space::XL;

actions!(
    overlay_menu,
    [
        SelectNext,
        SelectPrevious,
        SelectFirst,
        SelectLast,
        Confirm,
        OpenSubmenu,
        CloseSubmenu,
        Cancel,
        TabForward,
        TabBackward,
    ]
);

pub(crate) fn bindings() -> Vec<KeyBinding> {
    let context = Some(CONTEXT);
    vec![
        KeyBinding::new("down", SelectNext, context),
        KeyBinding::new("up", SelectPrevious, context),
        KeyBinding::new("home", SelectFirst, context),
        KeyBinding::new("pageup", SelectFirst, context),
        KeyBinding::new("end", SelectLast, context),
        KeyBinding::new("pagedown", SelectLast, context),
        KeyBinding::new("enter", Confirm, context),
        KeyBinding::new("space", Confirm, context),
        KeyBinding::new("right", OpenSubmenu, context),
        KeyBinding::new("left", CloseSubmenu, context),
        KeyBinding::new("escape", Cancel, context),
        KeyBinding::new("tab", TabForward, context),
        KeyBinding::new("shift-tab", TabBackward, context),
        // With a search field, the keys its text does not take.
        KeyBinding::new("down", SelectNext, Some(SEARCH_CONTEXT)),
        KeyBinding::new("up", SelectPrevious, Some(SEARCH_CONTEXT)),
        KeyBinding::new("pageup", SelectFirst, Some(SEARCH_CONTEXT)),
        KeyBinding::new("pagedown", SelectLast, Some(SEARCH_CONTEXT)),
        KeyBinding::new("enter", Confirm, Some(SEARCH_CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(SEARCH_CONTEXT)),
        KeyBinding::new("tab", TabForward, Some(SEARCH_CONTEXT)),
        KeyBinding::new("shift-tab", TabBackward, Some(SEARCH_CONTEXT)),
    ]
}

type OnClose = Rc<dyn Fn(&Dismiss, &mut Window, &mut App)>;

/// What a menu shows. It is kept for the exit once the menu closes.
#[derive(Clone)]
struct Shown {
    node: SharedString,
    label: SharedString,
    items: Rc<Vec<MenuItem>>,
    anchor: Anchor,
    placement: Placement,
    trigger: Option<SharedString>,
    min_width: Option<Pixels>,
    max_height: Option<Pixels>,
    search: Option<MenuSearch>,
    start: Option<SharedString>,
}

/// The search field over a menu's body (see the module documentation).
#[derive(Clone)]
pub struct MenuSearch {
    input: Entity<InputState>,
    label: SharedString,
    placeholder: Option<SharedString>,
    empty: SharedString,
}

impl MenuSearch {
    /// A field over `input`, which the owner keeps and filters its entries
    /// by; `label` names it.
    pub fn new(input: &Entity<InputState>, label: impl Into<SharedString>) -> Self {
        Self {
            input: input.clone(),
            label: label.into(),
            placeholder: None,
            empty: "No matches".into(),
        }
    }

    /// What the empty field shows.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// What the body says when no entry is left.
    pub fn empty(mut self, empty: impl Into<SharedString>) -> Self {
        self.empty = empty.into();
        self
    }

    fn query(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }
}

/// The search field's height with its margin and the hairline under it.
fn search_height() -> Pixels {
    FieldSize::Compact.height() + space::XS * 2. + stroke::HAIRLINE
}

#[derive(IntoElement)]
pub struct Menu {
    id: ElementId,
    open: bool,
    node: Option<(SharedString, SharedString)>,
    items: Vec<MenuItem>,
    anchor: Option<Anchor>,
    placement: Placement,
    trigger: Option<SharedString>,
    min_width: Option<Pixels>,
    max_height: Option<Pixels>,
    search: Option<MenuSearch>,
    start: Option<SharedString>,
    on_close: Option<OnClose>,
}

impl Menu {
    /// `id` names the menu's state among its owner's elements. Menus that
    /// should glide into one another, such as the pickers of one row of
    /// chips, are one menu whose content changes.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            open: false,
            node: None,
            items: Vec::new(),
            anchor: None,
            placement: Placement::default(),
            trigger: None,
            min_width: None,
            max_height: None,
            search: None,
            start: None,
            on_close: None,
        }
    }

    /// The entry highlighted as the menu opens, in place of its checked
    /// one, such as a section's own choice when a command opens the menu
    /// for it.
    pub fn start_at(mut self, entry: Option<impl Into<SharedString>>) -> Self {
        self.start = entry.map(Into::into);
        self
    }

    /// A search field over the body, which takes the keyboard as the menu
    /// opens. The owner filters the entries by its text.
    pub fn search(mut self, search: MenuSearch) -> Self {
        self.search = Some(search);
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// What the menu shows: `node` is its automation id, which its entries'
    /// ids start with, and `label` its name.
    pub fn content(
        mut self,
        node: impl Into<SharedString>,
        label: impl Into<SharedString>,
        items: Vec<MenuItem>,
    ) -> Self {
        self.node = Some((node.into(), label.into()));
        self.items = items;
        self
    }

    /// What the menu hangs from.
    pub fn anchor(mut self, anchor: &Anchor) -> Self {
        self.anchor = Some(anchor.clone());
        self
    }

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    /// The automation id of the control that opens the menu: it gets the
    /// keyboard back when the menu closes.
    pub fn trigger(mut self, id: impl Into<SharedString>) -> Self {
        self.trigger = Some(id.into());
        self
    }

    pub fn min_width(mut self, width: Pixels) -> Self {
        self.min_width = Some(width);
        self
    }

    /// A lower height cap than half the window.
    pub fn max_height(mut self, height: Pixels) -> Self {
        self.max_height = Some(height);
        self
    }

    /// Asked to close: an entry was chosen, Escape or Tab was pressed, or a
    /// press landed outside. The keyboard is already back on the trigger,
    /// except after a press outside.
    pub fn on_close(mut self, close: impl Fn(&Dismiss, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(close));
        self
    }

    /// What the owner wants shown, when it is open and says what.
    fn wanted(&mut self) -> Option<Shown> {
        if !self.open {
            return None;
        }
        let (node, label) = self.node.take()?;
        Some(Shown {
            node,
            label,
            items: Rc::new(std::mem::take(&mut self.items)),
            anchor: self.anchor.take()?,
            placement: self.placement,
            trigger: self.trigger.take(),
            min_width: self.min_width,
            max_height: self.max_height,
            search: self.search.take(),
            start: self.start.take(),
        })
    }
}

/// What a menu keeps for one of its levels: the root, then each submenu.
struct Level {
    slot: Slot,
    scroll: ScrollHandle,
    highlight: Option<SharedString>,
    /// The body row to bring out from under the edge fades once it is
    /// laid out ([`clear_fades`]).
    reveal: Rc<Cell<Option<usize>>>,
    /// The entry this level opens from, measured on every frame.
    anchor: Anchor,
}

impl Level {
    fn new() -> Self {
        Self {
            slot: Slot::new(),
            scroll: ScrollHandle::new(),
            highlight: None,
            reveal: Rc::default(),
            anchor: Anchor::new(),
        }
    }
}

struct MenuState {
    focus: FocusHandle,
    stage: Stage<Shown>,
    levels: Vec<Level>,
    /// The submenus open, outermost first, by entry id.
    path: Vec<SharedString>,
    /// The level the keys act on.
    active: usize,
    /// Whether the keyboard moved the highlight last.
    keyboard: bool,
    typed: Typed,
    /// The search field's text as last drawn.
    query: String,
}

impl MenuState {
    fn level(&mut self, index: usize) -> &mut Level {
        while self.levels.len() <= index {
            self.levels.push(Level::new());
        }
        &mut self.levels[index]
    }

    /// Back to the root, highlighting where a fresh menu starts.
    fn reset(&mut self, keyboard: bool) {
        self.path.clear();
        self.active = 0;
        self.keyboard = keyboard;
        self.typed.clear();
        for level in &mut self.levels {
            level.highlight = None;
        }
        let shown = self.stage.shown();
        let rows = shown
            .map(|shown| model::rows(&shown.items))
            .unwrap_or_default();
        let start = shown.and_then(|shown| shown.start.clone()).filter(|start| {
            model::reachable(&rows)
                .iter()
                .any(|entry| entry.id() == start)
        });
        if let Some(id) = start.or_else(|| model::initial(&rows, keyboard)) {
            self.highlight(0, id, &rows, keyboard);
        }
    }

    /// Highlights an entry of a level and brings it into view. The first and
    /// last entries bring the body's ends with them, such as a section's
    /// title above the first.
    fn highlight(&mut self, index: usize, id: SharedString, rows: &[Row], keyboard: bool) {
        let reachable = model::reachable(rows);
        let level = self.level(index);
        let scroll = &level.scroll;
        level.reveal.set(None);
        if reachable.first().is_some_and(|first| *first.id() == id) {
            scroll.set_offset(Point::default());
        } else if reachable.last().is_some_and(|last| *last.id() == id) {
            scroll.scroll_to_bottom();
        } else if let Some(row) = model::position(rows, &id) {
            // In view first, then clear of the fades once it is measured.
            scroll.scroll_to_item(row);
            level.reveal.set(Some(row));
        }
        if self.path.get(index) != Some(&id) {
            self.path.truncate(index);
        }
        self.level(index).highlight = Some(id);
        self.active = index;
        self.keyboard = keyboard;
    }

    /// Follows the search field's text: a changed text highlights the
    /// first entry left (or the checked one once the text is gone), and a
    /// highlight the filter removed moves to the first entry left.
    fn follow_query(&mut self, query: String, rows: &[Row]) {
        let changed = query != self.query;
        self.query = query;
        let reachable = model::reachable(rows);
        let kept = self
            .levels
            .first()
            .and_then(|level| level.highlight.as_ref())
            .is_some_and(|id| reachable.iter().any(|entry| entry.id() == id));
        if !changed && kept {
            return;
        }
        let next = if self.query.is_empty() {
            model::initial(rows, true)
        } else {
            model::step(rows, None, Step::First)
        };
        match next {
            Some(id) => self.highlight(0, id, rows, true),
            None => self.level(0).highlight = None,
        }
    }

    /// Opens the submenu of the entry `id` of a level.
    fn open_submenu(&mut self, index: usize, id: SharedString) {
        self.path.truncate(index);
        self.path.push(id.clone());
        self.level(index).highlight = Some(id);
        let child = self.level(index + 1);
        child.highlight = None;
        child.slot.opened();
    }
}

/// Answers the menu's input, with the content it showed when it was drawn.
struct Handler {
    state: Entity<MenuState>,
    items: Rc<Vec<MenuItem>>,
    trigger: Option<SharedString>,
    on_close: Option<OnClose>,
}

impl Handler {
    /// The rows of a level, while it is open.
    fn rows(&self, index: usize, path: &[SharedString]) -> Vec<Row> {
        if path.len() < index {
            return Vec::new();
        }
        model::items_at(&self.items, &path[..index])
            .map(model::rows)
            .unwrap_or_default()
    }

    fn step(&self, step: Step, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            let index = state.active;
            let rows = self.rows(index, &state.path);
            let current = state.level(index).highlight.clone();
            if let Some(id) = model::step(&rows, current.as_deref(), step) {
                state.highlight(index, id, &rows, true);
            }
            state.typed.clear();
            cx.notify();
        });
    }

    /// The highlighted entry of the active level.
    fn current(&self, cx: &App) -> (usize, Option<Entry>) {
        let state = self.state.read(cx);
        let index = state.active;
        let rows = self.rows(index, &state.path);
        let entry = state
            .levels
            .get(index)
            .and_then(|level| level.highlight.as_deref())
            .and_then(|id| model::entry(&rows, id))
            .cloned();
        (index, entry)
    }

    fn confirm(&self, window: &mut Window, cx: &mut App) {
        match self.current(cx) {
            (_, Some(Entry::Action(action))) if action.disabled.is_none() => {
                self.choose(&action, window, cx)
            }
            (index, Some(Entry::Submenu(submenu))) if submenu.disabled.is_none() => {
                self.enter(index, submenu.id, cx)
            }
            _ => {}
        }
    }

    /// Opens a submenu from the keyboard, highlighting its first entry.
    fn enter(&self, index: usize, id: SharedString, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            state.open_submenu(index, id);
            let rows = self.rows(index + 1, &state.path);
            match model::step(&rows, None, Step::First) {
                Some(first) => state.highlight(index + 1, first, &rows, true),
                None => state.active = index + 1,
            }
            state.keyboard = true;
            cx.notify();
        });
    }

    fn open_submenu(&self, cx: &mut App) {
        if let (index, Some(Entry::Submenu(submenu))) = self.current(cx)
            && submenu.disabled.is_none()
        {
            self.enter(index, submenu.id, cx);
        }
    }

    /// Closes the active submenu. False at the root.
    fn leave(&self, cx: &mut App) -> bool {
        self.state.update(cx, |state, cx| {
            if state.active == 0 {
                return false;
            }
            state.active -= 1;
            let active = state.active;
            state.path.truncate(active);
            state.keyboard = true;
            cx.notify();
            true
        })
    }

    fn cancel(&self, window: &mut Window, cx: &mut App) {
        if !self.leave(cx) {
            self.close(Dismiss::Escape, None, window, cx);
        }
    }

    fn type_ahead(&self, typed: &str, cx: &mut App) {
        let now = cx.background_executor().now();
        self.state.update(cx, |state, cx| {
            let index = state.active;
            let rows = self.rows(index, &state.path);
            let typed = state.typed.push(typed, now).to_string();
            let current = state.level(index).highlight.clone();
            if let Some(id) = model::typeahead(&rows, current.as_deref(), &typed) {
                state.highlight(index, id, &rows, true);
                cx.notify();
            }
        });
    }

    fn hover(&self, index: usize, id: &SharedString, hovered: bool, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            let rows = self.rows(index, &state.path);
            let Some(entry) = model::entry(&rows, id).filter(|entry| entry.enabled()) else {
                return;
            };
            if hovered {
                if let Entry::Submenu(_) = entry {
                    state.open_submenu(index, id.clone());
                }
                state.highlight(index, id.clone(), &rows, false);
            } else if !state.keyboard
                && state.path.get(index) != Some(id)
                && state.level(index).highlight.as_ref() == Some(id)
            {
                state.level(index).highlight = None;
            } else {
                return;
            }
            cx.notify();
        });
    }

    /// A click on an entry.
    fn activate(&self, index: usize, id: &SharedString, window: &mut Window, cx: &mut App) {
        let entry = {
            let state = self.state.read(cx);
            model::entry(&self.rows(index, &state.path), id).cloned()
        };
        match entry {
            Some(Entry::Action(action)) if action.disabled.is_none() => {
                self.choose(&action, window, cx)
            }
            Some(Entry::Submenu(submenu)) if submenu.disabled.is_none() => {
                self.state.update(cx, |state, cx| {
                    state.open_submenu(index, submenu.id.clone());
                    state.active = index;
                    cx.notify();
                });
            }
            _ => {}
        }
    }

    /// Runs an entry and closes the menu. The keyboard goes back to the
    /// trigger first, so an entry that moves it elsewhere wins.
    fn choose(&self, action: &Action, window: &mut Window, cx: &mut App) {
        self.give_back(None, window, cx);
        if let Some(select) = &action.on_select {
            select(window, cx);
        }
        if let Some(close) = &self.on_close {
            close(&Dismiss::Chosen, window, cx);
        }
    }

    fn give_back(&self, tab: Option<bool>, window: &mut Window, cx: &mut App) {
        let previous = self.state.read(cx).stage.previous_focus().cloned();
        give_back(self.trigger.as_deref(), previous.as_ref(), window, cx);
        match tab {
            Some(true) => window.focus_next(cx),
            Some(false) => window.focus_prev(cx),
            None => {}
        }
    }

    /// Asks the owner to close the menu. After a press outside, the keyboard
    /// stays where the press put it.
    fn close(&self, reason: Dismiss, tab: Option<bool>, window: &mut Window, cx: &mut App) {
        if reason != Dismiss::Outside {
            self.give_back(tab, window, cx);
        }
        if let Some(close) = &self.on_close {
            close(&reason, window, cx);
        }
    }

    fn outside(&self, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let slot = self
            .state
            .read(cx)
            .levels
            .first()
            .map(|level| level.slot.clone());
        if slot.is_some_and(|slot| slot.dismisses(position)) {
            self.close(Dismiss::Outside, None, window, cx);
        }
    }
}

/// The text a key types, for type-ahead: one visible character, with no
/// modifier but Shift.
fn typed(event: &KeyDownEvent) -> Option<String> {
    let keystroke = &event.keystroke;
    let modifiers = keystroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
        return None;
    }
    let text = keystroke
        .key_char
        .clone()
        .unwrap_or_else(|| keystroke.key.clone());
    let mut characters = text.chars();
    let character = characters.next()?;
    (characters.next().is_none() && !character.is_control() && !character.is_whitespace())
        .then_some(text)
}

/// How far each edge of a body fades: as far as it has more to show, up to
/// [`FADE`].
fn fades(scroll: &ScrollHandle) -> (Pixels, Pixels) {
    let offset = scroll.offset().y;
    let above = (-offset).max(px(0.)).min(FADE);
    let below = (scroll.max_offset().y + offset).max(px(0.)).min(FADE);
    (above, below)
}

/// Brings a highlighted row out from under the body's edge fades: the
/// scroll handle only brings it inside the body, where a fade may still
/// cover it (D-044). The row's measure comes from the last layout, so
/// the row waits, a frame at a time, until it is measured.
fn clear_fades(scroll: &ScrollHandle, reveal: &Cell<Option<usize>>, window: &mut Window) {
    let Some(row) = reveal.get() else {
        return;
    };
    let view = scroll.bounds();
    let Some(item) = scroll
        .bounds_for_item(row)
        .filter(|_| view.size.height > px(0.))
    else {
        window.request_animation_frame();
        return;
    };
    reveal.set(None);
    let offset = scroll.offset();
    // Measures are laid out unscrolled; the offset moves them.
    let top = item.top() + offset.y;
    let bottom = item.bottom() + offset.y;
    let mut y = offset.y;
    if top < view.top() + FADE {
        y += view.top() + FADE - top;
    } else if bottom > view.bottom() - FADE {
        y -= bottom - (view.bottom() - FADE);
    }
    let y = y.min(px(0.)).max(-scroll.max_offset().y);
    if y != offset.y {
        scroll.set_offset(Point { x: offset.x, y });
        window.refresh();
    }
}

/// The scroll cue as the control surface reads it: the edges of a body
/// that have more to show.
fn cue(above: Pixels, below: Pixels) -> &'static str {
    match (above > px(0.), below > px(0.)) {
        (false, false) => "none",
        (true, false) => "before",
        (false, true) => "after",
        (true, true) => "both",
    }
}

/// A fade from the surface's fill to clear, over one edge of a body.
fn fade(top: bool, height: Pixels, colors: &Colors) -> Div {
    let mut clear = colors.overlay;
    clear.a = 0.;
    let toward_the_middle = if top { 180. } else { 0. };
    div()
        .absolute()
        .left_0()
        .right_0()
        .h(height)
        .map(|edge| {
            if top {
                edge.top_0().rounded_t(radius::CARD)
            } else {
                edge.bottom_0().rounded_b(radius::CARD)
            }
        })
        .bg(linear_gradient(
            toward_the_middle,
            linear_color_stop(colors.overlay, 0.),
            linear_color_stop(clear, 1.),
        ))
}

/// Records a press starting or ending on an entry.
fn pressing<E>(
    press: &Entity<Interaction>,
    pressed: bool,
) -> impl Fn(&E, &mut Window, &mut App) + 'static {
    let press = press.clone();
    move |_, _, cx| {
        press.update(cx, |state, cx| {
            if state.pressed != pressed {
                state.pressed = pressed;
                cx.notify();
            }
        })
    }
}

/// The mark of a checked entry: 12 px at the menu's check line (PRM-25: 1.75).
fn check(color: gpui_kit::Hsla) -> gpui_kit::Svg {
    Glyph::new(glyph::XS, stroke::MENU_CHECK).icon(IconName::Check, color)
}

/// The surface's fill, edge and shadow, at the opacity of its presence.
fn chrome(opacity: f32, colors: &Colors) -> Div {
    div()
        .size_full()
        .rounded(radius::CARD)
        .elevated(Elevation::Popover, colors)
        .opacity(opacity)
}

/// What one frame of a menu draws with.
struct Draw {
    id: ElementId,
    state: Entity<MenuState>,
    handler: Rc<Handler>,
    colors: Colors,
    /// Whether it takes input: false while it leaves, and for the content it
    /// replaces.
    live: bool,
    /// Whether this is the content a switch replaces, which no longer owns
    /// the menu's levels.
    replaced: bool,
    /// The root's automation id, which every entry's starts with.
    root: SharedString,
    cap: Pixels,
}

impl Draw {
    /// One level of the menu: the root, or the submenu the open path reaches.
    fn level(
        &self,
        index: usize,
        shown: &Shown,
        node: Node,
        opacity: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let path = self.state.read(cx).path.clone();
        let items =
            model::items_at(&shown.items, &path[..index.min(path.len())]).unwrap_or_default();
        let rows = model::rows(items);
        let marks = model::has_marks(items);
        let (scroll, reveal, highlight, expanded, focus) = {
            let state = self.state.read(cx);
            let level = state.levels.get(index).filter(|_| !self.replaced);
            (
                level.map_or_else(ScrollHandle::new, |level| level.scroll.clone()),
                level.map(|level| level.reveal.clone()),
                level
                    .and_then(|level| level.highlight.clone())
                    .filter(|_| self.live),
                state.path.get(index).cloned().filter(|_| self.live),
                state.focus.clone(),
            )
        };
        let id = ElementId::Name(node.id.clone());
        // The root's search field, over its body.
        let search = shown.search.clone().filter(|_| index == 0);
        let cap = match &search {
            Some(_) => (self.cap - search_height()).max(ControlSize::Medium.height()),
            None => self.cap,
        };
        let empty = search
            .as_ref()
            .filter(|_| rows.is_empty())
            .map(|search| self.empty_line(&node.id, search.empty.clone()));
        let body = div()
            .id(child_id(&id, "body"))
            .flex()
            .flex_col()
            .p(space::XS)
            .max_h(cap)
            .overflow_y_scroll()
            .track_scroll(&scroll)
            // Every level is at least the menu's width; the root as wide as
            // its owner asks, if that is more.
            .min_w(
                shown
                    .min_width
                    .filter(|_| index == 0)
                    .map_or(tokens::menu::MIN_WIDTH, |width| {
                        width.max(tokens::menu::MIN_WIDTH)
                    }),
            )
            .children(rows.iter().map(|row| {
                self.row(
                    index,
                    row,
                    marks,
                    highlight.as_ref(),
                    expanded.as_ref(),
                    window,
                    cx,
                )
            }))
            .children(empty);
        if let Some(reveal) = reveal {
            clear_fades(&scroll, &reveal, window);
        }
        let (above, below) = fades(&scroll);
        let submenu = self.submenu(index, shown, window, cx);
        let colors = self.colors;
        let viewport = div()
            .relative()
            .child(body)
            .when(above > px(0.), |viewport| {
                viewport.child(fade(true, above, &colors))
            })
            .when(below > px(0.), |viewport| {
                viewport.child(fade(false, below, &colors))
            });
        let field = search
            .as_ref()
            .filter(|_| self.live)
            .map(|search| self.search_field(&node.id, search));
        let level = div()
            .id(id)
            .relative()
            .flex()
            .flex_col()
            .opacity(opacity)
            .children(field)
            .child(viewport)
            .children(submenu);
        // The scroll cue, for the control surface.
        let node = node.value(cue(above, below));
        if !self.live {
            return level.into_any_element();
        }
        let level = level
            .role(accesskit::Role::Menu)
            .aria_label(node.label.clone());
        if index > 0 {
            return level.automation(node).into_any_element();
        }
        // The root holds the keyboard for every level.
        let handler = &self.handler;
        level
            .track_focus(&focus)
            .key_context(if search.is_some() {
                SEARCH_CONTEXT
            } else {
                CONTEXT
            })
            .on_action({
                let handler = handler.clone();
                move |_: &SelectNext, _, cx| handler.step(Step::Next, cx)
            })
            .on_action({
                let handler = handler.clone();
                move |_: &SelectPrevious, _, cx| handler.step(Step::Previous, cx)
            })
            .on_action({
                let handler = handler.clone();
                move |_: &SelectFirst, _, cx| handler.step(Step::First, cx)
            })
            .on_action({
                let handler = handler.clone();
                move |_: &SelectLast, _, cx| handler.step(Step::Last, cx)
            })
            .on_action({
                let handler = handler.clone();
                move |_: &Confirm, window, cx| handler.confirm(window, cx)
            })
            .on_action({
                let handler = handler.clone();
                move |_: &OpenSubmenu, _, cx| handler.open_submenu(cx)
            })
            .on_action({
                let handler = handler.clone();
                move |_: &CloseSubmenu, _, cx| {
                    handler.leave(cx);
                }
            })
            .on_action({
                let handler = handler.clone();
                move |_: &Cancel, window, cx| handler.cancel(window, cx)
            })
            .on_action({
                let handler = handler.clone();
                move |_: &TabForward, window, cx| {
                    handler.close(Dismiss::Tab, Some(true), window, cx)
                }
            })
            .on_action({
                let handler = handler.clone();
                move |_: &TabBackward, window, cx| {
                    handler.close(Dismiss::Tab, Some(false), window, cx)
                }
            })
            .when(search.is_none(), |level| {
                let handler = handler.clone();
                level.on_key_down(move |event: &KeyDownEvent, _, cx| {
                    if let Some(text) = typed(event) {
                        handler.type_ahead(&text, cx);
                        cx.stop_propagation();
                    }
                })
            })
            // The field claims the list keys for its caret and its indent:
            // in a menu they move the highlight or leave it.
            .when(search.is_some(), |level| {
                let steps = |step: Step| {
                    let handler = handler.clone();
                    move |cx: &mut App| {
                        cx.stop_propagation();
                        handler.step(step, cx)
                    }
                };
                let (next, previous, first, last) = (
                    steps(Step::Next),
                    steps(Step::Previous),
                    steps(Step::First),
                    steps(Step::Last),
                );
                let (forward, backward) = (handler.clone(), handler.clone());
                level
                    .capture_action(move |_: &MoveDown, _, cx| next(cx))
                    .capture_action(move |_: &MoveUp, _, cx| previous(cx))
                    .capture_action(move |_: &MovePageUp, _, cx| first(cx))
                    .capture_action(move |_: &MovePageDown, _, cx| last(cx))
                    .capture_action(move |_: &IndentInline, window, cx| {
                        cx.stop_propagation();
                        forward.close(Dismiss::Tab, Some(true), window, cx)
                    })
                    .capture_action(move |_: &OutdentInline, window, cx| {
                        cx.stop_propagation();
                        backward.close(Dismiss::Tab, Some(false), window, cx)
                    })
            })
            .on_mouse_down_out({
                let handler = handler.clone();
                move |event: &MouseDownEvent, window, cx| {
                    handler.outside(event.position, window, cx)
                }
            })
            .automation(node.focus(&focus, window))
            .into_any_element()
    }

    /// The search field over the root's body: Enter chooses, Escape on an
    /// empty field closes.
    fn search_field(&self, root: &SharedString, search: &MenuSearch) -> impl IntoElement {
        let (choose, cancel) = (self.handler.clone(), self.handler.clone());
        let field = TextField::search(
            format!("{root}.search"),
            search.label.clone(),
            &search.input,
        )
        .size(FieldSize::Compact)
        .on_submit(move |_, window, cx| choose.confirm(window, cx))
        .on_cancel(move |window, cx| cancel.cancel(window, cx));
        let field = match &search.placeholder {
            Some(placeholder) => field.placeholder(placeholder.clone()),
            None => field,
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(div().p(space::XS).child(field))
            .child(div().h(stroke::HAIRLINE).bg(self.colors.hairline()))
    }

    /// The line that says no entry is left.
    fn empty_line(&self, root: &SharedString, words: SharedString) -> AnyElement {
        div()
            .flex_none()
            .px(ControlSize::Medium.padding())
            .py((ControlSize::Medium.height() - text::BODY.1) / 2.)
            .text_size(text::BODY.0)
            .line_height(text::BODY.1)
            .text_color(self.colors.text_tertiary)
            .child(words.clone())
            .automation(Node::new(format!("{root}.empty"), Role::Status, words))
            .into_any_element()
    }

    /// The submenu open from a level, drawn beside its entry.
    fn submenu(
        &self,
        index: usize,
        shown: &Shown,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        if !self.live {
            return None;
        }
        let path = self.state.read(cx).path.clone();
        let id = path.get(index)?;
        let parent = model::rows(model::items_at(&shown.items, &path[..index])?);
        let Some(Entry::Submenu(submenu)) = model::entry(&parent, id) else {
            return None;
        };
        let (slot, anchor) = self.state.update(cx, |state, _| {
            let level = state.level(index + 1);
            (level.slot.clone(), level.anchor.clone())
        });
        let level_id = child_id(&self.id, format!("level.{}", index + 1));
        let frame = presence(level_id.clone(), true, &Appearance::menu(), window, cx);
        let node = Node::new(
            format!("{}.submenu.{id}", self.root),
            Role::Menu,
            submenu.title.clone(),
        );
        let content = self.level(index + 1, shown, node, frame.opacity, window, cx);
        let surface = Surface::new(
            child_id(&level_id, "surface"),
            &slot,
            &anchor,
            chrome(frame.opacity, &self.colors),
            content,
        )
        .placement(
            Placement::new(Side::Right)
                .offset(space::XS)
                .shift(-space::XS),
        )
        .travel(overlay::travel(frame.offset));
        Some(Overlay::new(Layer::Popover, surface).into_any_element())
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        &self,
        index: usize,
        row: &Row,
        marks: bool,
        highlight: Option<&SharedString>,
        expanded: Option<&SharedString>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let colors = &self.colors;
        // The entries' start, and where their titles begin.
        let start = if marks {
            space::SM
        } else {
            ControlSize::Medium.padding()
        };
        let title_start = if marks {
            start + glyph::MD + space::SM
        } else {
            start
        };
        match row {
            Row::Label { id, title } => {
                let label = div()
                    .flex_none()
                    .pt(space::SM)
                    .pb(space::HAIR)
                    .pl(title_start)
                    .pr(ControlSize::Medium.padding())
                    .text_size(text::MICRO.0)
                    .line_height(text::MICRO.1)
                    .text_color(colors.text_tertiary)
                    .child(title.clone());
                if self.live {
                    label
                        .automation(Node::new(
                            format!("{}.section.{id}", self.root),
                            Role::Heading,
                            title.clone(),
                        ))
                        .into_any_element()
                } else {
                    label.into_any_element()
                }
            }
            Row::Rule => div()
                .flex_none()
                .mx(space::SM)
                .my(space::XS)
                .h(stroke::HAIRLINE)
                .bg(colors.hairline())
                .into_any_element(),
            Row::Entry(entry) => self.entry(
                index,
                entry,
                start,
                marks,
                highlight == Some(entry.id()),
                expanded == Some(entry.id()),
                window,
                cx,
            ),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn entry(
        &self,
        index: usize,
        entry: &Entry,
        start: Pixels,
        marks: bool,
        highlighted: bool,
        expanded: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let colors = &self.colors;
        let node_id: SharedString = format!("{}.item.{}", self.root, entry.id()).into();
        let id = ElementId::Name(node_id.clone());
        let enabled = entry.enabled();
        let press = tracker(&id, window, cx);
        let pressed = press.read(cx).pressed && highlighted;
        let interaction = Interaction {
            hovered: highlighted,
            pressed,
        };
        let alpha = Fill::ghost(cx).sample(&id, interaction, enabled, window, cx);
        let keyboard = self.state.read(cx).keyboard;

        let (checked, destructive, shortcut, command, subtitle) = match entry {
            Entry::Action(action) => (
                action.checked == Some(true),
                action.destructive,
                action.shortcut.clone(),
                action.command.clone(),
                action.subtitle.clone(),
            ),
            Entry::Submenu(submenu) => (false, false, None, None, submenu.subtitle.clone()),
        };
        let caption = entry.disabled().cloned().or(subtitle);
        let title_color = if destructive {
            colors.hue(Status::Danger).solid
        } else {
            colors.text
        };
        let submenu_anchor = matches!(entry, Entry::Submenu(_)).then(|| {
            self.state
                .update(cx, |state, _| state.level(index + 1).anchor.clone())
        });
        let trailing = match entry {
            Entry::Submenu(_) => Some(
                div()
                    .flex_none()
                    .ml(space::SM)
                    .child(
                        Glyph::MENU
                            .at(glyph::XXS)
                            .icon(IconName::ChevronRight, colors.text_tertiary),
                    )
                    .into_any_element(),
            ),
            Entry::Action(_) => shortcut.map(|shortcut| {
                div()
                    .flex_none()
                    .ml(space::SM)
                    .text_size(text::SMALL.0)
                    .text_color(colors.text_tertiary)
                    .child(shortcut)
                    .into_any_element()
            }),
        };

        let row = div()
            .id(id)
            .relative()
            .flex_none()
            .w_full()
            .flex()
            .items_center()
            .gap(space::SM)
            .min_h(ControlSize::Medium.height())
            // A single line sits in the middle of a medium row: 5 px above and below.
            .py((ControlSize::Medium.height() - text::BODY.1) / 2.)
            .pl(start)
            .pr(ControlSize::Medium.padding())
            .rounded(radius::CONTROL)
            .bg(colors.wash(alpha))
            .text_size(text::BODY.0)
            .line_height(text::BODY.1)
            .text_color(title_color)
            .when(!enabled, |row| row.opacity(tokens::DISABLED_OPACITY))
            .when(marks, |row| {
                row.child(
                    div()
                        .flex_none()
                        .size(glyph::MD)
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(checked, |slot| slot.child(check(title_color))),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(space::HAIR)
                    .child(div().truncate().child(entry.title().clone()))
                    .when_some(caption.clone(), |column, caption| {
                        column.child(
                            div()
                                .text_size(text::MICRO.0)
                                .line_height(text::MICRO.1)
                                .text_color(colors.text_tertiary)
                                .child(caption),
                        )
                    }),
            )
            .children(trailing)
            .when_some(submenu_anchor, |row, anchor| row.child(anchor.measure()));
        if !self.live {
            return row.into_any_element();
        }

        let mut node = Node::new(node_id, Role::MenuItem, entry.title().clone())
            .hovered(highlighted && !keyboard)
            .focused(highlighted)
            .focus_visible(highlighted && keyboard)
            .pressed(enabled && pressed)
            .checked(checked)
            .expanded(expanded)
            .disabled(!enabled);
        // The keyboard stays on the root; a screen reader follows the highlight.
        let row = row
            .role(accesskit::Role::MenuItem)
            .aria_label(entry.title().clone())
            .when_some(caption.clone(), |row, caption| {
                row.aria_description(caption)
            })
            .when(checked, |row| row.aria_toggled(accesskit::Toggled::True))
            .when(matches!(entry, Entry::Submenu(_)), |row| {
                row.aria_expanded(expanded)
            })
            .when(highlighted, |row| row.aria_active_descendant());
        node.description = caption;
        node.command = command;
        if !enabled {
            return row.automation(node).into_any_element();
        }
        let entry_id = entry.id().clone();
        let (on_hover, on_click) = (self.handler.clone(), self.handler.clone());
        let (hover_id, click_id) = (entry_id.clone(), entry_id);
        // The highlight answers hover, so only the press is tracked here.
        row.cursor_pointer()
            .on_mouse_down(MouseButton::Left, pressing(&press, true))
            .on_mouse_up(MouseButton::Left, pressing(&press, false))
            .on_mouse_up_out(MouseButton::Left, pressing(&press, false))
            .on_hover(move |hovered, _, cx| on_hover.hover(index, &hover_id, *hovered, cx))
            .on_click(move |_: &ClickEvent, window, cx| {
                on_click.activate(index, &click_id, window, cx)
            })
            .automation(node)
            .into_any_element()
    }
}

impl RenderOnce for Menu {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        overlay::bind_keys(cx);
        let now = cx.background_executor().now();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| MenuState {
            focus: cx.focus_handle(),
            stage: Stage::new(now),
            levels: Vec::new(),
            path: Vec::new(),
            active: 0,
            keyboard: false,
            typed: Typed::default(),
            query: String::new(),
        });
        let wanted = self.wanted();
        let open = wanted.is_some();
        let was_open = state.read(cx).stage.is_open();
        let (frame, showing) = appear(&self.id, was_open, open, window, cx);
        let keyboard = window.last_input_was_keyboard();
        let change = state.update(cx, |state, _| {
            let change = state
                .stage
                .sync(wanted, showing, |a, b| a.node == b.node, now);
            if matches!(change, Change::Opened | Change::Switched) {
                state.reset(keyboard);
                state.level(0).slot.opened();
            }
            change
        });
        // A search field: the highlight follows its text.
        let search = state.read(cx).stage.shown().and_then(|shown| {
            shown
                .search
                .clone()
                .map(|search| (search, shown.items.clone()))
        });
        if let Some((search, items)) = &search {
            let query = search.query(cx);
            let rows = model::rows(items);
            state.update(cx, |state, _| {
                if matches!(change, Change::Opened | Change::Switched) {
                    state.query = query.clone();
                }
                state.follow_query(query, &rows);
            });
        }
        state.update(cx, |state, cx| {
            // The search field takes the keyboard in the menu's place.
            let focus = match &search {
                Some((search, _)) => gpui_kit::Focusable::focus_handle(search.input.read(cx), cx),
                None => state.focus.clone(),
            };
            let trigger = state.stage.shown().and_then(|shown| shown.trigger.clone());
            state
                .stage
                .follow_focus(change, &focus, trigger, window, cx);
        });

        let drawn = state.read(cx).stage.shown().cloned();
        let Some(shown) = drawn.filter(|_| frame.is_drawn()) else {
            for level in &state.read(cx).levels {
                level.slot.hide();
            }
            // Out of the owner's flow, so a closed menu adds no gap there.
            return div().absolute().into_any_element();
        };
        let (fade_in, outgoing) = state.update(cx, |state, _| state.stage.fades(now));
        if state.read(cx).stage.is_fading(now) {
            window.request_animation_frame();
        }
        // PRM-24: 420 px, or half the window less 24 px if that is less.
        let half = (window.viewport_size().height / 2. - space::XXL).min(tokens::menu::MAX_HEIGHT);
        let draw = Draw {
            id: self.id.clone(),
            state: state.clone(),
            handler: Rc::new(Handler {
                state: state.clone(),
                items: shown.items.clone(),
                trigger: shown.trigger.clone(),
                on_close: self.on_close.clone(),
            }),
            colors: cx.theme().colors,
            live: open,
            replaced: false,
            root: shown.node.clone(),
            cap: shown
                .max_height
                .map_or(half, |cap| cap.min(half))
                .max(ControlSize::Medium.height()),
        };
        let node = Node::new(shown.node.clone(), Role::Menu, shown.label.clone());
        let content = draw.level(0, &shown, node, frame.opacity * fade_in, window, cx);
        let outgoing = outgoing.map(|(old, alpha)| {
            let node = Node::new(old.node.clone(), Role::Menu, old.label.clone());
            draw.replaced_by(&old)
                .level(0, &old, node, frame.opacity * alpha, window, cx)
        });

        // Levels that are not drawn take no presses.
        let drawn_levels = if open {
            state.read(cx).path.len() + 1
        } else {
            1
        };
        let slot = state.update(cx, |state, _| {
            for level in state.levels.iter().skip(drawn_levels) {
                level.slot.hide();
            }
            state.level(0).slot.clone()
        });
        let surface = Surface::new(
            child_id(&self.id, "surface"),
            &slot,
            &shown.anchor,
            chrome(frame.opacity, &draw.colors),
            content,
        )
        .placement(shown.placement)
        .travel(overlay::travel(frame.offset))
        .live(open)
        .moved(state.read(cx).stage.moved())
        .outgoing(outgoing);
        Overlay::new(Layer::Popover, surface).into_any_element()
    }
}

impl Draw {
    /// The same frame, for the content `old` that a switch replaces: drawn
    /// while it fades, taking no input.
    fn replaced_by(&self, old: &Shown) -> Self {
        Self {
            id: self.id.clone(),
            state: self.state.clone(),
            handler: Rc::new(Handler {
                state: self.state.clone(),
                items: old.items.clone(),
                trigger: old.trigger.clone(),
                on_close: None,
            }),
            colors: self.colors,
            live: false,
            replaced: true,
            root: old.node.clone(),
            cap: self.cap,
        }
    }
}
