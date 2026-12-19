//! The automation tree: every control and every meaningful region of a
//! window, as the last painted frame drew it.
//!
//! Tests, the local control server and, later, the platform accessibility
//! layer read this one tree, so a label is written once. An element declares
//! its [`Node`] with [`Automation::automation`]; every design-system control
//! does so itself and requires its id and label at construction.
//!
//! # Frames
//!
//! A node is recorded while its element paints, into an entry kept as GPUI
//! element state under the element's identity. The tree therefore follows
//! GPUI's own frame bookkeeping:
//!
//! - An element that paints, or that a cached view replays, carries its state
//!   into the new frame, and its node with it.
//! - An element that does not paint (removed, under a hidden ancestor, or laid
//!   out by a list whose layout was rolled back) leaves its state untouched;
//!   GPUI drops it when the frame ends, and its node goes too.
//!
//! Between two frames the tree holds exactly what the last completed frame
//! painted. Reads happen between frames, on the thread that draws.
//!
//! # Duplicates
//!
//! Two nodes sharing an id in one frame are a bug. Elements with different
//! identities but the same automation id are found when a [`Tree`] is built.
//! Two elements drawn with one GPUI identity (the same element id under the
//! same parent) share one entry: each claims it while painting and releases
//! the claim when GPUI frees the frame's elements, so a second claim within a
//! frame is seen and both nodes are kept.
//!
//! # Cost
//!
//! An entry is allocated once per element lifetime and its registry slot is
//! reused. Painting moves the declared node into the entry, behind one
//! element-state lookup on a precomputed hash: no allocation per frame. The
//! node's strings are the caller's, usually the same ones it draws. Building a
//! [`Tree`] is the only costly step, and it happens on read.

use gpui_kit::{
    A11ySubtreeBuilder, App, Bounds, Element, ElementId, FocusHandle, GlobalElementId,
    InspectorElementId, InteractiveElement, Interactivity, IntoElement, LayoutId, ParentElement,
    Pixels, Point, SharedString, StatefulInteractiveElement, StyleRefinement, Styled,
    WeakFocusHandle, Window, accesskit, point, px,
};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::{Rc, Weak};
use std::sync::Arc;

/// What kind of thing a node is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    Button,
    IconButton,
    Row,
    Tab,
    Menu,
    MenuItem,
    TextField,
    Switch,
    SegmentedControl,
    SegmentedOption,
    /// A field that shows one choice and opens a menu of the others: its
    /// label names the field and its value is the current choice.
    Select,
    Link,
    /// The handle that resizes the areas on either side of it.
    Splitter,
    Dialog,
    /// A modal dialog that asks about something urgent, such as a
    /// confirmation before deleting: it holds the keyboard until answered.
    /// Not to be confused with [`Role::Alert`], which never takes the keyboard.
    AlertDialog,
    /// A part of the window with a purpose, such as a pane or the sidebar.
    Region,
    List,
    Card,
    /// A message read when the person reaches it, such as a toast that
    /// something was saved.
    Notice,
    /// A message announced at once, without taking the keyboard: a failure,
    /// or an offer that expires, such as Undo. ARIA's `alert`, as
    /// [`Role::AlertDialog`] is its `alertdialog`.
    Alert,
    Message,
    /// A short state line, such as "Working" or "Loading chats".
    Status,
    Heading,
    Text,
}

impl Role {
    /// Whether a person acts on elements of this role. These must carry a label.
    pub fn is_interactive(self) -> bool {
        matches!(
            self,
            Self::Button
                | Self::IconButton
                | Self::Row
                | Self::Tab
                | Self::MenuItem
                | Self::TextField
                | Self::Switch
                | Self::SegmentedOption
                | Self::Select
                | Self::Link
                | Self::Splitter
        )
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// The live state of a node. Only the flags that are set are serialized.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct States {
    #[serde(skip_serializing_if = "is_false")]
    pub hovered: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub pressed: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub focused: bool,
    /// Focused with the focus ring showing: keyboard focus, or any focus of
    /// a text field.
    #[serde(skip_serializing_if = "is_false")]
    pub focus_visible: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub selected: bool,
    /// Shown beside the selected item rather than being it, such as the
    /// chat of the split view's other pane.
    #[serde(skip_serializing_if = "is_false")]
    pub beside: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub checked: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub expanded: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub disabled: bool,
    /// Shown for reading and copying, refusing edits, such as a text field.
    #[serde(skip_serializing_if = "is_false")]
    pub read_only: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub busy: bool,
    /// Holding a value that was refused; the description says why.
    #[serde(skip_serializing_if = "is_false")]
    pub invalid: bool,
    /// Holds the keyboard and the pointer until it is answered: the rest of
    /// the window is inert, such as behind a modal dialog.
    #[serde(skip_serializing_if = "is_false")]
    pub modal: bool,
    /// Holds something the person has not seen yet, such as a chat with a
    /// reply that came while another chat was shown.
    #[serde(skip_serializing_if = "is_false")]
    pub unread: bool,
    /// Painted with no visible area: scrolled out of its region or outside
    /// the window. Set by the frame, not by the element.
    #[serde(skip_serializing_if = "is_false")]
    pub clipped: bool,
}

/// What an element says about itself. The frame adds where it was drawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// A dotted path derived from data, never from a list position, such as
    /// `sidebar.row.<session>`. Stable across frames and launches.
    pub id: SharedString,
    pub role: Role,
    /// The accessible name: the visible text, or the tooltip of an icon.
    pub label: SharedString,
    /// The current value, such as a text field's text or a row's count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<SharedString>,
    /// Secondary text read after the label, such as a row's caption.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<SharedString>,
    #[serde(default)]
    pub states: States,
    /// The command the element runs, from the command table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<SharedString>,
    /// What gives the element the keyboard, so it can be focused by id.
    #[serde(skip)]
    focus_target: FocusTarget,
}

/// A weak handle to an element's focus. It is no part of what the element
/// says about itself: it is never serialized, and two nodes compare equal
/// whatever their handles.
#[derive(Clone, Default)]
struct FocusTarget(Option<WeakFocusHandle>);

impl PartialEq for FocusTarget {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for FocusTarget {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(if self.0.is_some() { "focusable" } else { "-" })
    }
}

impl Node {
    pub fn new(id: impl Into<SharedString>, role: Role, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            role,
            label: label.into(),
            value: None,
            description: None,
            states: States::default(),
            command: None,
            focus_target: FocusTarget::default(),
        }
    }

    /// Keeps the handle that gives the element the keyboard, so the control
    /// surface can focus it by id. [`Node::focus`] does it too.
    pub fn focusable(mut self, handle: &FocusHandle) -> Self {
        self.focus_target = FocusTarget(Some(handle.downgrade()));
        self
    }

    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn hovered(mut self, hovered: bool) -> Self {
        self.states.hovered = hovered;
        self
    }

    pub fn pressed(mut self, pressed: bool) -> Self {
        self.states.pressed = pressed;
        self
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.states.focused = focused;
        self
    }

    pub fn focus_visible(mut self, focus_visible: bool) -> Self {
        self.states.focus_visible = focus_visible;
        self
    }

    /// Reads both focus flags from the handle the element tracks, and keeps
    /// the handle (see [`Node::focusable`]).
    pub fn focus(self, handle: &FocusHandle, window: &Window) -> Self {
        let focused = handle.is_focused(window);
        self.focused(focused)
            .focus_visible(focused && window.last_input_was_keyboard())
            .focusable(handle)
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.states.selected = selected;
        self
    }

    pub fn beside(mut self, beside: bool) -> Self {
        self.states.beside = beside;
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.states.checked = checked;
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.states.expanded = expanded;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.states.disabled = disabled;
        self
    }

    pub fn busy(mut self, busy: bool) -> Self {
        self.states.busy = busy;
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.states.read_only = read_only;
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.states.invalid = invalid;
        self
    }

    pub fn modal(mut self, modal: bool) -> Self {
        self.states.modal = modal;
        self
    }

    pub fn unread(mut self, unread: bool) -> Self {
        self.states.unread = unread;
        self
    }
}

/// A rectangle in window coordinates, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    /// The middle of the rectangle, where a pointer aims at the element.
    pub fn center(&self) -> Point<Pixels> {
        point(px(self.x + self.width / 2.), px(self.y + self.height / 2.))
    }

    pub fn contains(&self, position: Point<Pixels>) -> bool {
        let (x, y) = (position.x.as_f32(), position.y.as_f32());
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }
}

impl From<Bounds<Pixels>> for Rect {
    fn from(bounds: Bounds<Pixels>) -> Self {
        Self {
            x: bounds.origin.x.as_f32(),
            y: bounds.origin.y.as_f32(),
            width: bounds.size.width.as_f32(),
            height: bounds.size.height.as_f32(),
        }
    }
}

/// Declares the automation node of an element.
pub trait Automation: IntoElement {
    /// Records `node` for this element every time it paints. The element keeps
    /// its own id if it has one; otherwise it takes the node's id.
    fn automation(self, node: Node) -> Automated<Self::Element> {
        Automated::new(self.into_element(), node)
    }
}

impl<T: IntoElement> Automation for T {}

/// An element whose node is recorded as it paints. It forwards layout,
/// painting, styling and input to the element it wraps.
pub struct Automated<E> {
    inner: E,
    /// The identity this element takes when the wrapped one has none.
    own_id: ElementId,
    node: Option<Node>,
    claim: Option<Rc<Entry>>,
}

impl<E: Element> Automated<E> {
    fn new(inner: E, node: Node) -> Self {
        debug_assert!(!node.id.is_empty(), "an automation id cannot be empty");
        Self {
            own_id: ElementId::Name(node.id.clone()),
            inner,
            node: Some(node),
            claim: None,
        }
    }

    /// The identity passed to the wrapped element: the shared one when it has
    /// an id of its own, none when this wrapper supplied it.
    fn inner_id<'a>(&self, id: Option<&'a GlobalElementId>) -> Option<&'a GlobalElementId> {
        if self.inner.id().is_some() { id } else { None }
    }
}

impl<E> Drop for Automated<E> {
    fn drop(&mut self) {
        // GPUI frees a frame's elements once the frame is drawn, which ends the claim.
        if let Some(entry) = self.claim.take() {
            entry.claims.set(entry.claims.get().saturating_sub(1));
        }
    }
}

impl<E: Element> Element for Automated<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.inner.id().or_else(|| Some(self.own_id.clone()))
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.inner.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let id = self.inner_id(id);
        self.inner.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let id = self.inner_id(id);
        self.inner
            .prepaint(id, inspector_id, bounds, request_layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let node = self.node.take().filter(|_| !in_inert_subtree());
        if let (Some(global_id), Some(node)) = (id, node) {
            self.claim = Some(record(global_id, node, bounds, window));
        }
        let id = self.inner_id(id);
        self.inner.paint(
            id,
            inspector_id,
            bounds,
            request_layout,
            prepaint,
            window,
            cx,
        );
    }

    fn a11y_role(&self) -> Option<accesskit::Role> {
        self.inner.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.inner.write_a11y_info(node);
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        self.inner.a11y_synthetic_children(prepaint, builder);
    }
}

impl<E: Element + Styled> Styled for Automated<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.inner.style()
    }
}

impl<E: Element + ParentElement> ParentElement for Automated<E> {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui_kit::AnyElement>) {
        self.inner.extend(elements);
    }
}

impl<E: Element + InteractiveElement> InteractiveElement for Automated<E> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.inner.interactivity()
    }
}

impl<E: Element + StatefulInteractiveElement> StatefulInteractiveElement for Automated<E> {}

thread_local! {
    /// How many [`Inert`] elements are painting their subtree now.
    static INERT: Cell<u32> = const { Cell::new(0) };
}

/// Whether the element painting now lies in an [`Inert`] subtree.
fn in_inert_subtree() -> bool {
    INERT.with(|depth| depth.get() > 0)
}

/// Draws `element` with no automation node in its subtree: it is shown but
/// cannot be acted on, such as a dialog that leaves, whose card swallows the
/// pointer while it fades. Its controls would otherwise be listed as
/// buttons a script could aim at.
pub fn inert<E: IntoElement>(element: E) -> Inert<E::Element> {
    Inert {
        inner: element.into_element(),
    }
}

/// See [`inert`]. It forwards layout and painting to the element it wraps.
pub struct Inert<E> {
    inner: E,
}

impl<E: Element> Element for Inert<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.inner.id()
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.inner.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.inner.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.inner
            .prepaint(id, inspector_id, bounds, request_layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        INERT.with(|depth| depth.set(depth.get() + 1));
        self.inner.paint(
            id,
            inspector_id,
            bounds,
            request_layout,
            prepaint,
            window,
            cx,
        );
        INERT.with(|depth| depth.set(depth.get() - 1));
    }
}

/// A window's identity for the registry. Each window owns its text system,
/// whose address is stable from its first frame and unique among live windows.
type WindowKey = usize;

fn window_key(window: &Window) -> WindowKey {
    Rc::as_ptr(window.text_system()) as *const () as usize
}

/// What one element drew in a frame.
#[derive(Clone)]
struct Painted {
    node: Node,
    bounds: Bounds<Pixels>,
}

#[derive(Default)]
struct Recorded {
    first: Option<Painted>,
    /// Other elements that painted with the same identity in the same frame.
    /// Empty unless there is a duplicate, so it never allocates otherwise.
    others: Vec<Painted>,
}

/// The node of one element identity, owned by GPUI's element state.
struct Entry {
    window: WindowKey,
    slot: Cell<usize>,
    path: GlobalElementId,
    /// Elements of the frame being drawn that painted with this identity.
    claims: Cell<u32>,
    recorded: RefCell<Recorded>,
}

#[derive(Default)]
struct Slots {
    entries: Vec<Weak<Entry>>,
    free: Vec<usize>,
}

thread_local! {
    static REGISTRY: RefCell<HashMap<WindowKey, Slots>> = RefCell::new(HashMap::new());
}

impl Entry {
    fn register(window: WindowKey, path: &GlobalElementId) -> Rc<Self> {
        let entry = Rc::new(Self {
            window,
            slot: Cell::new(usize::MAX),
            path: path.clone(),
            claims: Cell::new(0),
            recorded: RefCell::new(Recorded::default()),
        });
        REGISTRY.with(|registry| {
            let mut registry = registry.borrow_mut();
            let slots = registry.entry(window).or_default();
            let slot = slots.free.pop().unwrap_or_else(|| {
                slots.entries.push(Weak::new());
                slots.entries.len() - 1
            });
            slots.entries[slot] = Rc::downgrade(&entry);
            entry.slot.set(slot);
        });
        entry
    }

    fn claim(&self, painted: Painted) {
        let mut recorded = self.recorded.borrow_mut();
        if self.claims.get() == 0 {
            recorded.first = Some(painted);
            recorded.others.clear();
        } else {
            recorded.others.push(painted);
        }
        self.claims.set(self.claims.get() + 1);
    }
}

impl Drop for Entry {
    fn drop(&mut self) {
        let slot = self.slot.get();
        // The registry may already be gone when the thread ends.
        let _ = REGISTRY.try_with(|registry| {
            let Ok(mut registry) = registry.try_borrow_mut() else {
                return;
            };
            let Some(slots) = registry.get_mut(&self.window) else {
                return;
            };
            if let Some(entry) = slots.entries.get_mut(slot) {
                *entry = Weak::new();
                slots.free.push(slot);
            }
            if slots.free.len() == slots.entries.len() {
                registry.remove(&self.window);
            }
        });
    }
}

fn record(
    global_id: &GlobalElementId,
    mut node: Node,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) -> Rc<Entry> {
    let viewport = Bounds::new(Point::default(), window.viewport_size());
    let shown = bounds
        .intersect(&window.content_mask().bounds)
        .intersect(&viewport);
    node.states.clipped = shown.size.width <= px(0.) || shown.size.height <= px(0.);
    let key = window_key(window);
    let entry = window.with_element_state(global_id, |state: Option<Rc<Entry>>, _| {
        let entry = state.unwrap_or_else(|| Entry::register(key, global_id));
        (entry.clone(), entry)
    });
    entry.claim(Painted { node, bounds });
    entry
}

/// The handle that gives the keyboard to the node with this id, as the last
/// completed frame painted it. `None` when no such node is painted, or when
/// it does not take the keyboard.
pub fn focus_handle(window: &Window, id: &str) -> Option<FocusHandle> {
    REGISTRY.with(|registry| {
        let registry = registry.borrow();
        let slots = registry.get(&window_key(window))?;
        slots
            .entries
            .iter()
            .filter_map(Weak::upgrade)
            .find_map(|entry| {
                let recorded = entry.recorded.borrow();
                recorded
                    .first
                    .iter()
                    .chain(&recorded.others)
                    .find(|painted| painted.node.id == id)
                    .and_then(|painted| painted.node.focus_target.0.as_ref()?.upgrade())
            })
    })
}

/// The id and the bounds of the node that held the keyboard when the last
/// completed frame painted it, without building the tree.
pub fn focused(window: &Window) -> Option<(SharedString, Bounds<Pixels>)> {
    REGISTRY.with(|registry| {
        let registry = registry.borrow();
        let slots = registry.get(&window_key(window))?;
        slots
            .entries
            .iter()
            .filter_map(Weak::upgrade)
            .find_map(|entry| {
                let recorded = entry.recorded.borrow();
                recorded
                    .first
                    .iter()
                    .chain(&recorded.others)
                    .find(|painted| painted.node.states.focused)
                    .map(|painted| (painted.node.id.clone(), painted.bounds))
            })
    })
}

/// The tree of a window as its last completed frame painted it.
pub fn snapshot(window: &Window) -> Tree {
    let entries: Vec<Rc<Entry>> = REGISTRY.with(|registry| {
        registry
            .borrow()
            .get(&window_key(window))
            .map(|slots| slots.entries.iter().filter_map(Weak::upgrade).collect())
            .unwrap_or_default()
    });
    let mut items = Vec::with_capacity(entries.len());
    for (identity, entry) in entries.iter().enumerate() {
        let recorded = entry.recorded.borrow();
        let path: Arc<[ElementId]> = Arc::from(&*entry.path);
        for painted in recorded.first.iter().chain(&recorded.others) {
            items.push(Item {
                path: path.clone(),
                identity,
                node: painted.node.clone(),
                bounds: painted.bounds.into(),
            });
        }
    }
    Tree::build(items)
}

/// One recorded node before it is placed in the tree.
struct Item {
    path: Arc<[ElementId]>,
    /// Items with the same identity were drawn by elements sharing one GPUI id.
    identity: usize,
    node: Node,
    bounds: Rect,
}

/// A node placed in the tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TreeNode {
    #[serde(flatten)]
    pub node: Node,
    pub bounds: Rect,
    /// The id of the nearest ancestor that has a node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<SharedString>,
    pub depth: usize,
}

impl std::ops::Deref for TreeNode {
    type Target = Node;

    fn deref(&self) -> &Node {
        &self.node
    }
}

/// A rule of the tree that a frame broke.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Conflict {
    /// Several nodes carry the same id.
    DuplicateId { id: SharedString, count: usize },
    /// Several elements were drawn with one element identity, so they also
    /// share their pointer, focus and animation state.
    SharedElement { ids: Vec<SharedString> },
}

/// Every node of a window, parents before children, siblings top to bottom
/// and then left to right.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tree {
    pub nodes: Vec<TreeNode>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<Conflict>,
}

/// How many near ids a failed lookup names.
const NEAREST: usize = 5;

/// The number of single-character edits that turn `a` into `b`.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for (i, left) in a.chars().enumerate() {
        current[0] = i + 1;
        for (j, right) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(left != *right);
            current[j + 1] = substitution.min(previous[j + 1] + 1).min(current[j] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

/// The length of the common start of two ids, in characters.
fn shared_prefix(a: &str, b: &str) -> usize {
    a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count()
}

fn extend_hash(hash: u64, id: &ElementId) -> u64 {
    let mut hasher = DefaultHasher::new();
    hash.hash(&mut hasher);
    id.hash(&mut hasher);
    hasher.finish()
}

impl Tree {
    fn build(items: Vec<Item>) -> Self {
        // The parent of a node is the node whose element path is the longest
        // proper prefix of its own. Prefix hashes keep the search linear in
        // the path length.
        let prefixes: Vec<Vec<u64>> = items
            .iter()
            .map(|item| {
                let mut hashes = Vec::with_capacity(item.path.len() + 1);
                let mut hash = 0;
                hashes.push(hash);
                for id in item.path.iter() {
                    hash = extend_hash(hash, id);
                    hashes.push(hash);
                }
                hashes
            })
            .collect();
        let mut by_path: HashMap<u64, Vec<usize>> = HashMap::with_capacity(items.len());
        for (index, hashes) in prefixes.iter().enumerate() {
            by_path
                .entry(hashes[hashes.len() - 1])
                .or_default()
                .push(index);
        }
        let parents: Vec<Option<usize>> = items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                (1..item.path.len()).rev().find_map(|length| {
                    by_path
                        .get(&prefixes[index][length])?
                        .iter()
                        .copied()
                        .find(|&candidate| *items[candidate].path == item.path[..length])
                })
            })
            .collect();

        let mut roots = Vec::new();
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); items.len()];
        for (index, parent) in parents.iter().enumerate() {
            match parent {
                Some(parent) => children[*parent].push(index),
                None => roots.push(index),
            }
        }
        let order = |a: &usize, b: &usize| {
            let (a, b) = (&items[*a], &items[*b]);
            a.bounds
                .y
                .total_cmp(&b.bounds.y)
                .then(a.bounds.x.total_cmp(&b.bounds.x))
                .then_with(|| a.node.id.cmp(&b.node.id))
        };
        roots.sort_by(order);
        for list in &mut children {
            list.sort_by(order);
        }

        let mut nodes = Vec::with_capacity(items.len());
        let mut stack: Vec<(usize, usize)> = roots.iter().rev().map(|&root| (root, 0)).collect();
        while let Some((index, depth)) = stack.pop() {
            let item = &items[index];
            nodes.push(TreeNode {
                node: item.node.clone(),
                bounds: item.bounds,
                parent: parents[index].map(|parent| items[parent].node.id.clone()),
                depth,
            });
            stack.extend(
                children[index]
                    .iter()
                    .rev()
                    .map(|&child| (child, depth + 1)),
            );
        }

        let mut conflicts = Vec::new();
        let mut counts: HashMap<&SharedString, usize> = HashMap::new();
        for item in &items {
            *counts.entry(&item.node.id).or_default() += 1;
        }
        let mut duplicated: Vec<_> = counts.into_iter().filter(|(_, count)| *count > 1).collect();
        duplicated.sort();
        conflicts.extend(
            duplicated
                .into_iter()
                .map(|(id, count)| Conflict::DuplicateId {
                    id: id.clone(),
                    count,
                }),
        );
        let mut identities: HashMap<usize, Vec<SharedString>> = HashMap::new();
        for item in &items {
            identities
                .entry(item.identity)
                .or_default()
                .push(item.node.id.clone());
        }
        let mut shared: Vec<Vec<SharedString>> = identities
            .into_values()
            .filter(|ids| ids.len() > 1)
            .map(|mut ids| {
                ids.sort();
                ids
            })
            .collect();
        shared.sort();
        conflicts.extend(
            shared
                .into_iter()
                .map(|ids| Conflict::SharedElement { ids }),
        );

        Self { nodes, conflicts }
    }

    /// The node with this id. With a duplicate, the first one in tree order.
    pub fn get(&self, id: &str) -> Option<&TreeNode> {
        self.nodes.iter().find(|node| &*node.id == id)
    }

    /// The node with this id, which the test requires.
    #[track_caller]
    pub fn expect(&self, id: &str) -> &TreeNode {
        self.get(id).unwrap_or_else(|| {
            panic!(
                "no automation node `{id}` in the frame of {} nodes. Nearest ids: {:?}",
                self.nodes.len(),
                self.nearest(id, NEAREST)
            )
        })
    }

    /// Up to `count` ids of the frame most like `id`, closest first: what a
    /// test most likely meant when it names a node that is not there.
    pub fn nearest(&self, id: &str, count: usize) -> Vec<&str> {
        let mut scored: Vec<(usize, std::cmp::Reverse<usize>, &str)> = self
            .nodes
            .iter()
            .map(|node| {
                let candidate = node.id.as_ref();
                (
                    edit_distance(id, candidate),
                    std::cmp::Reverse(shared_prefix(id, candidate)),
                    candidate,
                )
            })
            .collect();
        scored.sort();
        scored.dedup_by_key(|(_, _, candidate)| *candidate);
        scored
            .into_iter()
            .take(count)
            .map(|(_, _, candidate)| candidate)
            .collect()
    }

    pub fn contains(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    /// The node with this id followed by all its descendants.
    pub fn subtree(&self, id: &str) -> &[TreeNode] {
        let Some(start) = self.nodes.iter().position(|node| &*node.id == id) else {
            return &[];
        };
        let depth = self.nodes[start].depth;
        let end = self.nodes[start + 1..]
            .iter()
            .position(|node| node.depth <= depth)
            .map_or(self.nodes.len(), |offset| start + 1 + offset);
        &self.nodes[start..end]
    }

    /// The direct children of the node with this id.
    pub fn children<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a TreeNode> + 'a {
        self.nodes
            .iter()
            .filter(move |node| node.parent.as_deref() == Some(id))
    }

    pub fn conflicts(&self) -> &[Conflict] {
        &self.conflicts
    }

    /// Fails when two nodes of the frame share an id or an element.
    #[track_caller]
    pub fn assert_no_conflicts(&self) {
        assert!(
            self.conflicts.is_empty(),
            "the frame breaks the automation tree rules: {:?}",
            self.conflicts
        );
    }

    /// Interactive nodes a person could not name: they have no label.
    pub fn unlabeled(&self) -> impl Iterator<Item = &TreeNode> {
        self.nodes
            .iter()
            .filter(|node| node.role.is_interactive() && node.label.trim().is_empty())
    }
}

#[cfg(test)]
mod tests {
    // The toolkit exports its own `test` attribute, so nothing is imported wholesale here.
    use super::{Conflict, Item, Node, Rect, Role, Tree};
    use gpui_kit::{ElementId, SharedString};
    use std::sync::Arc;

    fn path(ids: &[&'static str]) -> Arc<[ElementId]> {
        ids.iter().map(|id| ElementId::from(*id)).collect()
    }

    fn item(identity: usize, ids: &[&'static str], node: Node, y: f32) -> Item {
        Item {
            path: path(ids),
            identity,
            node,
            bounds: Rect {
                x: 0.,
                y,
                width: 10.,
                height: 10.,
            },
        }
    }

    fn ids(tree: &Tree) -> Vec<&str> {
        tree.nodes.iter().map(|node| node.id.as_ref()).collect()
    }

    #[test]
    fn places_each_node_under_its_nearest_recorded_ancestor() {
        let tree = Tree::build(vec![
            item(
                0,
                &["root", "view", "sidebar", "list", "b"],
                Node::new("sidebar.row.b", Role::Row, "B"),
                40.,
            ),
            item(
                1,
                &["root", "view", "sidebar"],
                Node::new("sidebar", Role::Region, "Chats"),
                0.,
            ),
            item(
                2,
                &["root", "view", "sidebar", "list", "a"],
                Node::new("sidebar.row.a", Role::Row, "A"),
                20.,
            ),
            item(
                3,
                &["root", "pane"],
                Node::new("pane.1", Role::Region, "Pane"),
                0.,
            ),
        ]);
        // Siblings run top to bottom; ties fall back to the id.
        assert_eq!(
            ids(&tree),
            ["pane.1", "sidebar", "sidebar.row.a", "sidebar.row.b"]
        );
        let row = tree.expect("sidebar.row.a");
        assert_eq!(row.parent.as_deref(), Some("sidebar"));
        assert_eq!(row.depth, 1);
        assert_eq!(tree.expect("pane.1").parent, None);
        assert_eq!(
            tree.children("sidebar")
                .map(|node| node.id.as_ref())
                .collect::<Vec<_>>(),
            ["sidebar.row.a", "sidebar.row.b"]
        );
        assert_eq!(tree.subtree("sidebar").len(), 3);
        assert_eq!(tree.subtree("pane.1").len(), 1);
        assert!(tree.subtree("missing").is_empty());
        tree.assert_no_conflicts();
    }

    #[test]
    fn a_missing_id_is_answered_with_the_ids_most_like_it() {
        let nodes = [
            "pane.1.composer.send",
            "pane.1.composer.stop",
            "pane.2.composer.send",
            "sidebar.row.s1",
        ];
        let tree = Tree::build(
            nodes
                .iter()
                .enumerate()
                .map(|(index, id)| {
                    item(
                        index,
                        &[*id],
                        Node::new(*id, Role::Button, "Control"),
                        index as f32,
                    )
                })
                .collect(),
        );
        assert_eq!(
            tree.nearest("pane.1.composer.sned", 2),
            ["pane.1.composer.send", "pane.1.composer.stop"]
        );
        // At equal distance, the id sharing the longer start comes first.
        assert_eq!(
            tree.nearest("pane.3.composer.send", 2),
            ["pane.1.composer.send", "pane.2.composer.send"]
        );
        let message = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            tree.expect("pane.1.composer.sned");
        }))
        .unwrap_err();
        let message = message.downcast_ref::<String>().unwrap();
        assert!(message.contains("`pane.1.composer.sned`"), "{message}");
        assert!(
            message.contains("Nearest ids: [\"pane.1.composer.send\", "),
            "{message}"
        );
    }

    #[test]
    fn a_path_prefix_that_only_shares_a_name_is_not_a_parent() {
        let tree = Tree::build(vec![
            item(
                0,
                &["a", "b"],
                Node::new("outer", Role::Region, "Outer"),
                0.,
            ),
            item(
                1,
                &["a", "c", "d"],
                Node::new("inner", Role::Button, "Inner"),
                0.,
            ),
        ]);
        assert_eq!(tree.expect("inner").parent, None);
    }

    #[test]
    fn reports_the_same_id_on_two_elements() {
        let tree = Tree::build(vec![
            item(0, &["a", "x"], Node::new("same", Role::Button, "One"), 0.),
            item(1, &["b", "x"], Node::new("same", Role::Button, "Two"), 10.),
            item(2, &["c"], Node::new("other", Role::Button, "Other"), 20.),
        ]);
        assert_eq!(
            tree.conflicts(),
            [Conflict::DuplicateId {
                id: "same".into(),
                count: 2
            }]
        );
        assert_eq!(
            tree.get("same").map(|node| node.label.as_ref()),
            Some("One")
        );
    }

    #[test]
    fn reports_two_elements_drawn_with_one_identity() {
        let tree = Tree::build(vec![
            item(0, &["a", "x"], Node::new("first", Role::Row, "First"), 0.),
            item(
                0,
                &["a", "x"],
                Node::new("second", Role::Row, "Second"),
                10.,
            ),
        ]);
        assert_eq!(
            tree.conflicts(),
            [Conflict::SharedElement {
                ids: vec![SharedString::from("first"), SharedString::from("second")]
            }]
        );
        assert_eq!(tree.nodes.len(), 2);
    }

    #[test]
    #[should_panic(expected = "breaks the automation tree rules")]
    fn a_duplicate_fails_the_assertion() {
        Tree::build(vec![
            item(0, &["a"], Node::new("same", Role::Button, "One"), 0.),
            item(1, &["b"], Node::new("same", Role::Button, "Two"), 0.),
        ])
        .assert_no_conflicts();
    }

    #[test]
    fn lists_interactive_nodes_without_a_label() {
        let tree = Tree::build(vec![
            item(0, &["a"], Node::new("blank", Role::IconButton, " "), 0.),
            item(1, &["b"], Node::new("region", Role::Region, ""), 0.),
            item(2, &["c"], Node::new("named", Role::Button, "Named"), 0.),
        ]);
        let unlabeled: Vec<_> = tree.unlabeled().map(|node| node.id.as_ref()).collect();
        assert_eq!(unlabeled, ["blank"]);
    }

    #[test]
    fn serializes_set_flags_only_and_reads_back() {
        let tree = Tree::build(vec![
            item(0, &["a"], Node::new("sidebar", Role::Region, "Chats"), 0.),
            item(
                1,
                &["a", "b"],
                Node::new("sidebar.row.s1", Role::Row, "Fix the build")
                    .value("5m")
                    .description("Working")
                    .selected(true)
                    .busy(true)
                    .command("chat.open"),
                20.,
            ),
        ]);
        let json = serde_json::to_value(&tree).unwrap();
        let row = &json["nodes"][1];
        assert_eq!(row["id"], "sidebar.row.s1");
        assert_eq!(row["role"], "row");
        assert_eq!(row["parent"], "sidebar");
        assert_eq!(row["depth"], 1);
        assert_eq!(row["value"], "5m");
        assert_eq!(row["command"], "chat.open");
        assert_eq!(
            row["states"],
            serde_json::json!({"selected": true, "busy": true})
        );
        assert_eq!(
            row["bounds"],
            serde_json::json!({"x": 0.0, "y": 20.0, "width": 10.0, "height": 10.0})
        );
        assert!(json.get("conflicts").is_none());
        assert_eq!(json["nodes"][0].get("parent"), None);

        let read: Tree = serde_json::from_value(json).unwrap();
        assert_eq!(read, tree);
    }

    #[test]
    fn rect_center_and_containment() {
        let rect = Rect {
            x: 10.,
            y: 20.,
            width: 30.,
            height: 40.,
        };
        let center = rect.center();
        assert_eq!((center.x.as_f32(), center.y.as_f32()), (25., 40.));
        assert!(rect.contains(center));
        assert!(!rect.contains(gpui_kit::point(gpui_kit::px(40.), gpui_kit::px(20.))));
    }
}
