//! Floating surfaces: chrome that floats over scrolling content, each drawn
//! with its elevation through [`Elevate::elevated`].
//!
//! # Jump to latest
//!
//! [`JumpToLatest`] brings a transcript back to its end (12-gaps 6, PRM-23):
//! a 32 px floating round icon button ([`IconButtonVariant::Floating`] at
//! [`ControlSize::Large`]) with the jump symbol. It arrives over 160 ms and
//! leaves over 140 ms on the reference's in-out curve, rising 12 px as it
//! comes ([`Appearance::jump`], MOT-12); under reduced motion it fades in
//! place. While it leaves it takes no click. Its states are the floating
//! icon button's: hover and press washes over the floating fill, the focus
//! ring, disabled. Where it stands, such as above the composer, is the
//! caller's.
//!
//! # Action bar
//!
//! [`ActionBar`] is a capsule of buttons on the floating surface, such as the
//! Inbox's dock (FEE-24): the floating fill, a hairline edge, the floating
//! shadow, padded and spaced by [`dock::PADDING`] and [`dock::GAP`]. Its
//! buttons are the caller's, usually extra large round icon buttons, so the
//! bar keeps the reference's 46 px height (see [`dock`]); a [`BarDivider`],
//! a 1 by 18 hairline rule with 2 px either side, separates two groups. The
//! reference's bar carries a two-layer shadow of its own; ours takes the one
//! floating shadow every floating surface shares.
//!
//! # Composer plate
//!
//! [`ComposerPlate`] is the composer card's surface (CMP-02): radius 24, a
//! step above the transcript ([`Elevation::Composer`]: the raised fill, a
//! hairline edge, one soft shadow), holding the caller's content. The
//! reference blurs what lies beneath a translucent fill; our renderer cannot
//! blur, so the fill is opaque.
//!
//! While files are dragged over it, a ring in the secondary text colour
//! fades in around it, [`metrics::COMPOSER_DROP_RING`] wide and as far
//! outside its edge (ICO-37: the reference's macOS ring, on every
//! platform), over [`motion::drop_ring`] (better than CMP-02, whose ring
//! swaps with no transition). A plate that takes dropped files
//! ([`ComposerPlate::on_drop_paths`]) rings itself while files are dragged
//! over it, and only then: of two cards in two panes, only the one under the
//! pointer lights (better than CMP-03, which lights every card).
//!
//! # Automation
//!
//! - Jump to latest: the icon button's node, `<id>`, with its command; none
//!   while it is hidden.
//! - Action bar and composer plate: a region `<id>` with the caller's label.
//!   The bar's buttons are their own nodes; a divider has none.

use crate::automation::{Automation as _, Node, Role};
use crate::icon::{IconButton, IconButtonVariant, Symbol};
use crate::interaction::child_id;
use crate::metrics;
use crate::motion::{self, Appearance, presence};
use crate::theme::{ActiveTheme as _, Elevate, Elevation};
use crate::tokens::{ControlSize, dock, radius, stroke};
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, ExternalPaths, InteractiveElement as _, IntoElement,
    ParentElement, Refineable as _, RenderOnce, SharedString, StyleRefinement, Styled, Window, div,
};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

/// The jump button's size (12-gaps 6: "a 32 px floating round button").
pub const JUMP_SIZE: ControlSize = ControlSize::Large;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The button that brings a transcript back to its end. See the module
/// documentation.
#[derive(IntoElement)]
pub struct JumpToLatest {
    id: SharedString,
    label: SharedString,
    shown: bool,
    command: Option<SharedString>,
    shortcut: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl JumpToLatest {
    /// `id` is the button's automation id. `shown` is whether the end of the
    /// transcript is out of view: pass it on every frame, so the button can
    /// arrive and leave.
    pub fn new(id: impl Into<SharedString>, shown: bool) -> Self {
        Self {
            id: id.into(),
            label: "Jump to latest".into(),
            shown,
            command: None,
            shortcut: None,
            on_click: None,
        }
    }

    /// Another name for the action, the tooltip and the accessible name.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// The id of the command the button runs, from the application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// The chord that runs the same command, shown in the tooltip.
    pub fn shortcut(mut self, shortcut: Option<SharedString>) -> Self {
        self.shortcut = shortcut;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for JumpToLatest {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = child_id(&ElementId::Name(self.id.clone()), "jump");
        let frame = presence(key, self.shown, &Appearance::jump(), window, cx);
        if !frame.is_drawn() {
            return div().into_any_element();
        }
        // A button on its way out takes no click.
        let handler = self.on_click.filter(|_| self.shown);
        let button = IconButton::new(self.id, Symbol::JumpToLatest, self.label)
            .variant(IconButtonVariant::Floating)
            .size(JUMP_SIZE)
            .shortcut(self.shortcut)
            .when_some(self.command, |button, command| button.command(command))
            .on_click(move |event, window, cx| {
                if let Some(handler) = &handler {
                    handler(event, window, cx);
                }
            });
        div()
            .relative()
            .flex_none()
            .top(frame.offset.y)
            .left(frame.offset.x)
            .opacity(frame.opacity)
            .child(button)
            .into_any_element()
    }
}

/// The upright rule between two groups of an [`ActionBar`].
#[derive(IntoElement)]
pub struct BarDivider;

impl RenderOnce for BarDivider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .w(stroke::HAIRLINE)
            .h(dock::DIVIDER)
            .mx(dock::DIVIDER_MARGIN)
            .bg(cx.theme().colors.hairline())
    }
}

/// A floating capsule of buttons. See the module documentation.
#[derive(IntoElement)]
pub struct ActionBar {
    id: SharedString,
    label: SharedString,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl ActionBar {
    /// `id` is the automation id, `label` names the bar, such as "Actions".
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// A rule between the buttons before and the buttons after.
    pub fn divider(mut self) -> Self {
        self.children.push(BarDivider.into_any_element());
        self
    }
}

impl ParentElement for ActionBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ActionBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ActionBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let mut bar = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(dock::GAP)
            .p(dock::PADDING)
            .rounded(radius::PILL)
            .elevated(Elevation::Floating, &colors);
        bar.style().refine(&self.style);
        bar.children(self.children)
            .automation(Node::new(self.id, Role::Region, self.label))
    }
}

/// The composer card's surface. See the module documentation.
#[derive(IntoElement)]
pub struct ComposerPlate {
    id: SharedString,
    label: SharedString,
    drop_target: bool,
    drop: Option<DropPaths>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl ComposerPlate {
    /// `id` is the automation id, `label` names the region, such as
    /// "Composer".
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            drop_target: false,
            drop: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Rings the plate as files dragged over it do, such as in the gallery.
    pub fn drop_target(mut self, drop_target: bool) -> Self {
        self.drop_target = drop_target;
        self
    }

    /// Takes files dropped from the system's file manager: hovered is the
    /// owner's, kept between frames, and says whether files are dragged over
    /// the plate now; on_drop receives the dropped paths.
    pub fn on_drop_paths(
        mut self,
        hovered: Rc<Cell<bool>>,
        on_drop: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.drop = Some(DropPaths {
            hovered,
            on_drop: Rc::new(on_drop),
        });
        self
    }
}

type DropHandler = Rc<dyn Fn(&[PathBuf], &mut Window, &mut App)>;

/// What a plate that takes dropped files keeps.
struct DropPaths {
    hovered: Rc<Cell<bool>>,
    on_drop: DropHandler,
}

/// Sets whether files are dragged over the plate, drawing again on a change.
fn set_hovered(hovered: &Cell<bool>, now: bool, window: &mut Window) {
    if hovered.replace(now) != now {
        window.refresh();
    }
}

impl ParentElement for ComposerPlate {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ComposerPlate {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ComposerPlate {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let hovered = self.drop.as_ref().is_some_and(|drop| drop.hovered.get());
        let ringed = self.drop_target || hovered;
        let marked = transition(
            (ElementId::Name(self.id.clone()), "drop"),
            if ringed { 1. } else { 0. },
            motion::drop_ring(),
            window,
            cx,
        );
        // Outside the edge, so the card itself never moves or changes.
        let ring = (marked > 0.).then(|| {
            let offset = metrics::COMPOSER_DROP_RING_GAP + metrics::COMPOSER_DROP_RING;
            // Placed from inside the plate's own hairline edge.
            let inset = offset + stroke::HAIRLINE;
            div()
                .absolute()
                .top(-inset)
                .left(-inset)
                .right(-inset)
                .bottom(-inset)
                .rounded(metrics::COMPOSER_RADIUS + offset)
                .border(metrics::COMPOSER_DROP_RING)
                .border_color(colors.text_secondary)
                .opacity(marked)
        });
        let mut node = Node::new(self.id, Role::Region, self.label);
        if hovered {
            node = node.value("dropping");
        }
        let mut plate = div()
            .relative()
            .flex()
            .flex_col()
            .rounded(metrics::COMPOSER_RADIUS)
            .elevated(Elevation::Composer, &colors);
        plate.style().refine(&self.style);
        plate
            .when_some(self.drop, |plate, drop| {
                let (moving, leaving, dropped) =
                    (drop.hovered.clone(), drop.hovered.clone(), drop.hovered);
                let on_drop = drop.on_drop;
                plate
                    // Every move of a drag from the file manager, over the
                    // plate or not: only the plate under the pointer rings.
                    .on_drag_move::<ExternalPaths>(move |event, window, _| {
                        let over = event.bounds.contains(&event.event.position);
                        set_hovered(&moving, over, window);
                    })
                    .on_file_drop_exit(move |_, window, _| set_hovered(&leaving, false, window))
                    .on_drop::<ExternalPaths>(move |paths, window, cx| {
                        set_hovered(&dropped, false, window);
                        on_drop(paths.paths(), window, cx);
                    })
            })
            .children(self.children)
            .children(ring)
            .automation(node)
    }
}
