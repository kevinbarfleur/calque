//! A virtual list: a long scrolled column that builds only what the view
//! shows (F-057; LST-07, PRM-18).
//!
//! # Content
//!
//! The owner describes the whole column each time it draws it, which costs
//! no element: a [`Content`] of items, each as high as its kind says
//! ([`Kind`]), in groups. Nothing is measured, so the list knows where every
//! item lies and how high the column is before it builds anything, and it
//! builds only the items the view shows. The chat list's rows are 38, 28 and
//! 32 px high by kind (LST-08), and a transcript's messages give their own.
//!
//! A group is a run of items and groups drawn in one box, which the owner
//! decorates (an automation region, say). Its height is what it holds times
//! the share of it that shows: a fold that opens or closes gives the share
//! its spring has reached on each frame (`motion::fold`), its content is
//! drawn from its top and clipped at its moving bottom, as the measured
//! reveal draws a body (`motion::reveal`), and what follows it glides with
//! it. A group that shows nothing is left out of the content by its owner,
//! with all it holds.
//!
//! # Drawing
//!
//! [`VirtualList::view`] draws the scroll area: first its lead, elements laid
//! out as any element above the items and measured on each frame (a notice,
//! a loader), then the items whose box meets the band the window could show
//! at the current scroll, each placed at its offset, inside the boxes of the
//! groups that hold them. The band is as high as the window, so a list that
//! grows with its window never shows a gap for a frame. Items the owner
//! keeps alive are drawn wherever they lie, clipped away by the scroll area
//! when out of view: the item that holds the keyboard keeps it while it is
//! scrolled away, and a list's one tab stop stays reachable by Tab. A fold
//! that opens or closes over many items shows each as a sliver for a few
//! frames: the thickest are built, a few bands' worth at most
//! ([`Layout::drawn`]), so no draw costs the whole list.
//!
//! # Scrolling
//!
//! The scroll offset is the scroll area's, which the wheel moves and which
//! redraws the list's view. The list keeps it within the column when the
//! column shrinks. A scroll the owner asks for ([`VirtualList::reveal`]) is
//! applied by the next draw, from the content it draws: an item above the
//! view comes to sit `inset` under its top, or the list goes back to its top
//! when the item shows whole there; an item below comes to the bottom edge;
//! an item in view stays where it is ([`reveal_offset`]). A reveal asked
//! while a fold moves holds until the folds rest, unless something else
//! scrolls the list meanwhile, so the item stays in view while what lies
//! above it opens or closes.

#[cfg(test)]
mod tests;

use gpui_kit::{
    AnyElement, Div, ElementId, InteractiveElement as _, IntoElement as _, ParentElement as _,
    Pixels, ScrollHandle, Stateful, StatefulInteractiveElement as _, Styled as _, Window, div,
    point, px,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// What gives an item its height: its kind.
pub trait Kind {
    /// The item's height in the column.
    fn height(&self) -> Pixels;
}

/// Builds the elements of what the list draws.
pub trait Draw<I, G> {
    /// The element of an item, drawn in a box of its height.
    fn item(&mut self, item: &I) -> AnyElement;
    /// A group's box, placed and holding what it draws, decorated by the
    /// owner: an automation region, say.
    fn group(&mut self, group: &G, body: Div) -> AnyElement;
}

enum Entry<K, I, G> {
    Item {
        key: Option<K>,
        item: I,
        height: Pixels,
    },
    Group {
        group: G,
        /// The share of what it holds that shows, from 0 to 1.
        shown: f32,
        /// The index after its last entry.
        end: usize,
    },
}

/// The whole column, in order: items and groups of them.
pub struct Content<K, I, G> {
    entries: Vec<Entry<K, I, G>>,
    open: Vec<usize>,
    items: usize,
}

impl<K, I, G> Default for Content<K, I, G> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            open: Vec::new(),
            items: 0,
        }
    }
}

impl<K, I: Kind, G> Content<K, I, G> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an item no request names.
    pub fn item(&mut self, item: I) {
        self.push(None, item);
    }

    /// Adds an item known by `key`, which [`VirtualList::reveal`] and the
    /// items kept alive name.
    pub fn keyed(&mut self, key: K, item: I) {
        self.push(Some(key), item);
    }

    fn push(&mut self, key: Option<K>, item: I) {
        let height = item.height();
        self.entries.push(Entry::Item { key, item, height });
        self.items += 1;
    }

    /// Opens a group: what is added until [`Self::end`] is its content, of
    /// which the share `shown` shows (1 at rest, between 0 and 1 while it
    /// folds).
    pub fn group(&mut self, group: G, shown: f32) {
        self.open.push(self.entries.len());
        self.entries.push(Entry::Group {
            group,
            shown: shown.clamp(0., 1.),
            // Open until closed: to the end of the column.
            end: usize::MAX,
        });
    }

    /// Closes the group opened last.
    pub fn end(&mut self) {
        if let Some(at) = self.open.pop() {
            let after = self.entries.len();
            if let Entry::Group { end, .. } = &mut self.entries[at] {
                *end = after;
            }
        }
    }

    /// How many items the column holds, drawn or not.
    pub fn items(&self) -> usize {
        self.items
    }

    /// Whether the column holds nothing.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Whether a group folds now: shows part of what it holds.
    pub fn moves(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| matches!(entry, Entry::Group { shown, .. } if *shown < 1.))
    }

    fn close_all(&mut self) {
        while !self.open.is_empty() {
            self.end();
        }
    }
}

/// Where an entry lies in the column, from the top of the first item.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub top: Pixels,
    /// Its height as drawn: a folding group's share of its content.
    pub height: Pixels,
    /// Where a folding group around it cuts it, at its bottom or above.
    pub clip: Pixels,
    parent: Option<usize>,
}

impl Place {
    /// Whether any of it shows, folds considered.
    pub fn shows(&self) -> bool {
        self.clip > self.top
    }
}

/// Where every entry of a [`Content`] lies.
pub struct Layout {
    places: Vec<Place>,
    height: Pixels,
}

impl Layout {
    /// Lays out `content`: each item under the one before it, each group as
    /// high as its share of what it holds.
    pub fn of<K, I, G>(content: &Content<K, I, G>) -> Self {
        let entries = &content.entries;
        let mut places = vec![Place::default(); entries.len()];
        // The groups open at the entry being placed, innermost last.
        let mut open: Vec<usize> = Vec::new();
        let mut cursor = px(0.);
        let close = |open: &mut Vec<usize>, places: &mut Vec<Place>, cursor: &mut Pixels, at| {
            while let Some(&group) = open.last() {
                let Entry::Group { shown, end, .. } = &entries[group] else {
                    unreachable!("only groups are opened");
                };
                if *end > at {
                    break;
                }
                open.pop();
                let place = &mut places[group];
                place.height = (*cursor - place.top) * *shown;
                *cursor = place.top + place.height;
            }
        };
        for (index, entry) in entries.iter().enumerate() {
            close(&mut open, &mut places, &mut cursor, index);
            places[index].top = cursor;
            places[index].parent = open.last().copied();
            match entry {
                Entry::Item { height, .. } => {
                    places[index].height = *height;
                    cursor += *height;
                }
                Entry::Group { .. } => open.push(index),
            }
        }
        close(&mut open, &mut places, &mut cursor, usize::MAX);
        // Each entry is cut where its groups end: parents come first.
        for index in 0..places.len() {
            let bottom = places[index].top + places[index].height;
            places[index].clip = match places[index].parent {
                Some(parent) => bottom.min(places[parent].clip),
                None => bottom,
            };
        }
        Self {
            places,
            height: cursor,
        }
    }

    /// The column's height.
    pub fn height(&self) -> Pixels {
        self.height
    }

    /// Where the entry at `index` lies.
    pub fn place(&self, index: usize) -> Option<Place> {
        self.places.get(index).copied()
    }

    /// Which entries are drawn: the items that show inside `band` (top and
    /// bottom, in the column), folds considered, the items `kept`, and every
    /// group around one of them.
    ///
    /// A fold that opens or closes over many items shows each as a sliver
    /// on its first and last frames. The thickest are built, up to
    /// [`SLIVERS`] times as many as the band holds items of the shortest
    /// kind, so no draw builds more than a few bands' worth, whatever the
    /// fold holds; what goes is a few pixels high.
    pub fn drawn<K, I, G>(
        &self,
        content: &Content<K, I, G>,
        band: (Pixels, Pixels),
        kept: &[usize],
    ) -> Vec<bool> {
        let (from, to) = band;
        let mut drawn = vec![false; self.places.len()];
        let mut shown: Vec<(usize, f32)> = Vec::new();
        let mut shortest: Option<Pixels> = None;
        for (index, (place, entry)) in self.places.iter().zip(&content.entries).enumerate() {
            if let Entry::Item { height, .. } = entry {
                let seen = place.clip.min(to) - place.top.max(from);
                if seen > px(0.) {
                    shown.push((index, seen.as_f32()));
                }
                if *height > px(0.) {
                    shortest = Some(shortest.map_or(*height, |least| least.min(*height)));
                }
            }
        }
        if let Some(shortest) = shortest {
            let budget = ((to - from) / shortest).ceil().max(1.) as usize * SLIVERS;
            if shown.len() > budget {
                shown.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
                shown.truncate(budget);
            }
        }
        for (index, _) in shown {
            drawn[index] = true;
        }
        for &index in kept {
            if index < drawn.len() {
                drawn[index] = true;
            }
        }
        // Children come after their groups: walking back up marks a group
        // once any of its content is drawn.
        for index in (0..drawn.len()).rev() {
            if drawn[index]
                && let Some(parent) = self.places[index].parent
            {
                drawn[parent] = true;
            }
        }
        drawn
    }
}

/// How many bands' worth of items a draw builds at most, while folds show
/// many as slivers (see [`Layout::drawn`]).
pub const SLIVERS: usize = 3;

/// The scroll offset (zero at the top, negative once scrolled) that brings
/// an item spanning `item` into a view spanning `view` (top and bottom, in
/// the same coordinates, the item's at the current `offset`): an item above
/// the view comes to sit `inset` under its top, or the list goes back to
/// its top when the item shows whole there; an item below comes to the
/// bottom edge; an item inside stays where it is.
pub fn reveal_offset(
    offset: Pixels,
    item: (Pixels, Pixels),
    view: (Pixels, Pixels),
    inset: Pixels,
) -> Pixels {
    let (top, bottom) = item;
    let (view_top, view_bottom) = view;
    let band_top = view_top + inset;
    if top < band_top {
        // Where the item lies with the list at its top.
        let resting_bottom = bottom - offset;
        if resting_bottom <= view_bottom {
            px(0.)
        } else {
            offset + (band_top - top)
        }
    } else if bottom > view_bottom {
        offset + (view_bottom - bottom).max(band_top - top)
    } else {
        offset
    }
}

/// A scroll the owner asked for, applied by the next draw.
struct Reveal<K> {
    key: K,
    inset: Pixels,
}

/// What the last draw drew, for the control surface and the tests.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drawn {
    /// The items of the column.
    pub items: usize,
    /// The items built, kept ones included.
    pub built: usize,
    /// The column's height, lead and padding left out.
    pub height: Pixels,
}

/// A virtual list's state, kept by its owner between frames.
pub struct VirtualList<K> {
    scroll: ScrollHandle,
    reveal: RefCell<Option<Reveal<K>>>,
    /// A reveal applied while a fold moved, and the offset it left: the
    /// next draw applies it again unless the scroll moved meanwhile.
    holding: RefCell<Option<(Reveal<K>, Pixels)>>,
    /// The lead's height on the last frame.
    lead: Rc<Cell<Pixels>>,
    drawn: Cell<Drawn>,
}

impl<K> Default for VirtualList<K> {
    fn default() -> Self {
        Self {
            scroll: ScrollHandle::new(),
            reveal: RefCell::new(None),
            holding: RefCell::new(None),
            lead: Rc::default(),
            drawn: Cell::default(),
        }
    }
}

impl<K: PartialEq> VirtualList<K> {
    /// The scroll area's handle: its offset and its bounds.
    pub fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }

    /// Asks the next draw to bring the item known by `key` into view, `inset`
    /// under the top of the view when it comes from above.
    pub fn reveal(&self, key: K, inset: Pixels) {
        *self.reveal.borrow_mut() = Some(Reveal { key, inset });
    }

    /// Whether a scroll waits for the next draw.
    pub fn has_request(&self) -> bool {
        self.reveal.borrow().is_some()
    }

    /// What the last draw drew.
    pub fn drawn(&self) -> Drawn {
        self.drawn.get()
    }

    /// The list of `content`, to draw with [`View::build`].
    pub fn view<I: Kind, G>(
        &self,
        id: impl Into<ElementId>,
        content: Content<K, I, G>,
    ) -> View<'_, K, I, G> {
        View {
            list: self,
            id: id.into(),
            content,
            lead: Vec::new(),
            keep: Vec::new(),
            padding: (px(0.), px(0.)),
        }
    }
}

/// A virtual list being drawn (see the module).
pub struct View<'a, K, I, G> {
    list: &'a VirtualList<K>,
    id: ElementId,
    content: Content<K, I, G>,
    lead: Vec<AnyElement>,
    keep: Vec<K>,
    padding: (Pixels, Pixels),
}

impl<K: PartialEq, I: Kind, G> View<'_, K, I, G> {
    /// Elements laid out above the items, scrolling with them.
    pub fn lead(mut self, lead: impl IntoIterator<Item = AnyElement>) -> Self {
        self.lead.extend(lead);
        self
    }

    /// Items drawn wherever they lie, by key.
    pub fn keep(mut self, keys: impl IntoIterator<Item = K>) -> Self {
        self.keep.extend(keys);
        self
    }

    /// Space above the lead and below the last item, inside the scroll.
    pub fn padding(mut self, top: Pixels, bottom: Pixels) -> Self {
        self.padding = (top, bottom);
        self
    }

    fn index_of(&self, key: &K) -> Option<usize> {
        self.content
            .entries
            .iter()
            .position(|entry| matches!(entry, Entry::Item { key: Some(own), .. } if own == key))
    }

    /// The scroll area, holding the lead and the items that show. The owner
    /// adds its size, its side padding, its listeners and its node.
    pub fn build(mut self, draw: &mut impl Draw<I, G>, window: &mut Window) -> Stateful<Div> {
        self.content.close_all();
        let layout = Layout::of(&self.content);
        let list = self.list;
        let scroll = &list.scroll;
        let (top, bottom) = self.padding;
        let lead = list.lead.get();
        // Where the items start in the scrolled column.
        let start = top + lead;
        let column = start + layout.height() + bottom;
        let viewport = scroll.bounds().size.height;
        let mut offset = scroll.offset();

        // A scroll asked for, from where the items lie now. Without a view
        // yet, it waits for the frame that lays one out. Asked while a fold
        // moves, it holds until the folds rest, as long as nothing else
        // scrolls the list: the item stays in view while what is above it
        // grows or shrinks.
        let held = list
            .holding
            .borrow_mut()
            .take()
            .filter(|(_, left)| *left == offset.y)
            .map(|(reveal, _)| reveal);
        let request = list.reveal.borrow_mut().take().or(held);
        let mut applied = None;
        if let Some(Reveal { key, inset }) = request {
            if viewport <= px(0.) {
                *list.reveal.borrow_mut() = Some(Reveal { key, inset });
                window.request_animation_frame();
            } else if let Some(place) = self.index_of(&key).and_then(|at| layout.place(at)) {
                let item_top = start + place.top + offset.y;
                offset.y = reveal_offset(
                    offset.y,
                    (item_top, item_top + place.height),
                    (px(0.), viewport),
                    inset,
                );
                applied = Some(Reveal { key, inset });
            }
        }
        // Within the column, which may have shrunk since the last frame.
        if viewport > px(0.) {
            let deepest = -(column - viewport).max(px(0.));
            offset.y = offset.y.clamp(deepest, px(0.));
        }
        if let Some(reveal) = applied
            && self.content.moves()
        {
            *list.holding.borrow_mut() = Some((reveal, offset.y));
        }
        if offset != scroll.offset() {
            scroll.set_offset(point(offset.x, offset.y));
        }

        // The band the window could show, in the items' coordinates.
        let from = -offset.y - start;
        let band = (from, from + window.viewport_size().height);
        let kept: Vec<usize> = self
            .keep
            .iter()
            .filter_map(|key| self.index_of(key))
            .collect();
        let drawn = layout.drawn(&self.content, band, &kept);
        let built = self
            .content
            .entries
            .iter()
            .zip(&drawn)
            .filter(|(entry, drawn)| **drawn && matches!(entry, Entry::Item { .. }))
            .count();
        list.drawn.set(Drawn {
            items: self.content.items,
            built,
            height: layout.height(),
        });

        let entries = std::mem::take(&mut self.content.entries);
        let mut slots: Vec<Option<Entry<K, I, G>>> = entries.into_iter().map(Some).collect();
        let items = place_children(&mut slots, 0..drawn.len(), px(0.), &layout, &drawn, draw);

        // The lead's height, measured on the column (the scroll area keeps
        // its children's bounds for itself): a change draws the list again
        // so the band follows it.
        let measured = list.lead.clone();
        let view = window.current_view();
        let column = div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .on_children_prepainted(move |bounds, _, cx| {
                let height = bounds.first().map_or(px(0.), |lead| lead.size.height);
                if measured.get() != height {
                    measured.set(height);
                    cx.notify(view);
                }
            })
            .child(
                div()
                    .w_full()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .children(self.lead),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex_none()
                    .h(layout.height())
                    .children(items),
            );
        div()
            .id(self.id)
            .track_scroll(scroll)
            .overflow_y_scroll()
            .pt(top)
            .pb(bottom)
            .flex()
            .flex_col()
            .child(column)
    }
}

/// The drawn entries of `range`, each placed in a box at its offset from
/// `origin`, the top of the box that holds them.
fn place_children<K, I, G>(
    slots: &mut [Option<Entry<K, I, G>>],
    range: std::ops::Range<usize>,
    origin: Pixels,
    layout: &Layout,
    drawn: &[bool],
    draw: &mut impl Draw<I, G>,
) -> Vec<AnyElement> {
    let mut elements = Vec::new();
    let mut index = range.start;
    while index < range.end {
        let place = layout.places[index];
        let next = match &slots[index] {
            Some(Entry::Group { end, .. }) => *end,
            _ => index + 1,
        };
        if drawn[index] {
            let placed = div()
                .absolute()
                .left_0()
                .right_0()
                .top(place.top - origin)
                .h(place.height);
            match slots[index].take() {
                Some(Entry::Item { item, .. }) => {
                    elements.push(placed.child(draw.item(&item)).into_any_element());
                }
                Some(Entry::Group { group, shown, end }) => {
                    let children =
                        place_children(slots, index + 1..end, place.top, layout, drawn, draw);
                    // Moving, it is cut at its share; at rest it clips
                    // nothing, so a focus ring may reach past it.
                    let body = if shown < 1. {
                        placed.overflow_hidden()
                    } else {
                        placed
                    };
                    elements.push(draw.group(&group, body.children(children)));
                }
                None => {}
            }
        }
        index = next;
    }
    elements
}
