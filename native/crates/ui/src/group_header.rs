//! The header of a group of chats in the sidebar: a project, "Needs
//! attention", "Archived" (ROW-19, LST-08, LST-10).
//!
//! # Anatomy
//!
//! 32 px high, its 11 on 13 semibold label set 5 px above its bottom edge
//! (most of the air above it, so the label belongs to the rows under it) and
//! 14 px from its left edge, the titles' edge. A header that folds its group
//! is a button 24 px high along that bottom edge, whose label fills the
//! width; while the group is collapsed it ends with the number of chats it
//! hides (same type, weight 400, tabular numbers) and the one disclosure
//! chevron ([`DisclosureMark`], pointing right), 4 px apart, 6 px from the
//! button's end (ROW-19). Expanded, the label stands alone.
//!
//! A header may carry an action at its end, such as a project's "+" that
//! starts a chat in it. The action is drawn only while the pointer is over
//! the header, while the header's button holds keyboard focus, or while the
//! action itself holds keyboard focus, so Tab reaches it from the header (the
//! reference's desktop sidebar has no "+"; inventory, 02-gaps item 7). Its
//! place is kept while it is hidden, so nothing moves when it shows.
//!
//! # States
//!
//! | State | Look |
//! | --- | --- |
//! | Rest | no fill; the label and the count in the secondary ink, the chevron in the tertiary |
//! | Hover | the hover wash; the label moves to the primary ink and the chevron to the secondary; the action shows |
//! | Pressed | the pressed wash, at once |
//! | Focus visible | the focus ring, for keyboard focus only; the action shows |
//! | Collapsed | the count and the chevron after the label |
//!
//! Selected, disabled, busy, loading, empty and error do not apply: a group
//! is not chosen, always folds, does no work, and its rows say what it
//! holds. A header that does not fold (built without [`GroupHeader::fold`])
//! is a heading with no pointer states.
//!
//! # Keyboard and pointer
//!
//! A click on the label, the count or the chevron, Enter and Space fold or
//! unfold the group. Left collapses an expanded group and Right expands a
//! collapsed one; otherwise the key goes on to the list around it.
//!
//! # Automation
//!
//! A header that folds is a button named by its label, `<id>`, with the
//! expanded, hovered, pressed, focused and focus-visible states, the hidden
//! count as its description while collapsed (as a [`Disclosure`]'s summary)
//! and its command. A header that does not fold is the heading `<id>`. The
//! action is an icon button with its own id, in the tree only while drawn.
//!
//! # Values chosen here
//!
//! - The reference declares no hover or pressed style for the header's
//!   buttons (ROW-19); ours takes the ghost washes, as every quiet control
//!   does, on a 24 px band the width of the header (better than the
//!   original, inventory README item 16).
//! - The chevron is the design system's one disclosure mark, 13 px, where
//!   the reference draws a 12 px `ChevronRight` (ICO-34, D-063).
//!
//! [`Disclosure`]: crate::Disclosure

use crate::automation::{self, Automation as _, Node, Role};
use crate::disclosure::{DisclosureMark, ToggleHandler, arrow, inks};
use crate::focus;
use crate::icon::{IconButton, IconName};
use crate::interaction::{Fill, Interaction, TrackInteraction as _, child_id, tracker};
use crate::list_row::{emphasis, tabular};
use crate::theme::ActiveTheme as _;
use crate::tokens::{ControlSize, radius, session_row, space};
use gpui_kit::base::Button as Control;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div,
};
use std::rc::Rc;

/// The height of the band a folding header's button takes along the
/// header's bottom edge, and of its action: a small control's.
pub const BAND: ControlSize = ControlSize::Small;

/// What a collapsed header says after its label: how many chats it hides.
pub fn count(hidden: usize) -> SharedString {
    hidden.to_string().into()
}

/// Whether a header's action is drawn: while the pointer is over the
/// header, while its button holds keyboard focus, or while the action holds
/// keyboard focus itself (see the module documentation).
pub fn shows_action(hovered: bool, focus_visible: bool, action_focused: bool) -> bool {
    hovered || focus_visible || action_focused
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// How a header folds its group.
struct Fold {
    collapsed: bool,
    hidden: usize,
    command: Option<SharedString>,
    on_toggle: Option<ToggleHandler>,
}

/// The action at a header's end.
struct Action {
    id: SharedString,
    label: SharedString,
    command: Option<SharedString>,
    on_click: ClickHandler,
}

/// The header of a group of chats; see the module documentation.
#[derive(IntoElement)]
pub struct GroupHeader {
    id: SharedString,
    label: SharedString,
    fold: Option<Fold>,
    action: Option<Action>,
    preview: Option<Interaction>,
    preview_focus: bool,
}

impl GroupHeader {
    /// `id` is the automation id: the button's when the header folds, the
    /// heading's otherwise. `label` is drawn and names it.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            fold: None,
            action: None,
            preview: None,
            preview_focus: false,
        }
    }

    /// Makes the header fold its group: `collapsed` is the caller's state,
    /// `hidden` how many chats the collapsed group hides.
    pub fn fold(mut self, collapsed: bool, hidden: usize) -> Self {
        let fold = self.fold.get_or_insert(Fold {
            collapsed,
            hidden,
            command: None,
            on_toggle: None,
        });
        fold.collapsed = collapsed;
        fold.hidden = hidden;
        self
    }

    /// The id of the command the header's button runs, from the
    /// application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        if let Some(fold) = self.fold.as_mut() {
            fold.command = Some(command.into());
        }
        self
    }

    /// Called with the expanded state the person asks for, from a click,
    /// Enter, Space, Right or Left.
    pub fn on_toggle(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        if let Some(fold) = self.fold.as_mut() {
            fold.on_toggle = Some(Rc::new(handler));
        }
        self
    }

    /// The "+" at the header's end: `id` is its automation id, `label` its
    /// tooltip and accessible name, `command` what it runs.
    pub fn action(
        mut self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        command: Option<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some(Action {
            id: id.into(),
            label: label.into(),
            command,
            on_click: Rc::new(on_click),
        });
        self
    }

    /// Draws the header in a pointer state, for the gallery.
    pub fn preview(mut self, interaction: Interaction) -> Self {
        self.preview = Some(interaction);
        self
    }

    /// Draws the header with keyboard focus, for the gallery.
    pub fn preview_focus(mut self) -> Self {
        self.preview_focus = true;
        self
    }
}

impl RenderOnce for GroupHeader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let (size, line) = session_row::HEADER_TYPE;
        let id = ElementId::Name(self.id.clone());
        // The whole header's pointer state shows the action.
        let area = child_id(&id, "area");
        let area_state = tracker(&area, window, cx);
        let area_hovered = self
            .preview
            .map_or(area_state.read(cx).hovered, |preview| preview.hovered);

        let (title, focus_visible) = match self.fold {
            None => (
                div()
                    .flex_1()
                    .min_w_0()
                    .pl(session_row::LEAD)
                    .pb(session_row::HEADER_BOTTOM)
                    .child(
                        div()
                            .text_size(size)
                            .line_height(line)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text_secondary)
                            .truncate()
                            .child(self.label.clone())
                            .automation(Node::new(self.id.clone(), Role::Heading, self.label)),
                    )
                    .into_any_element(),
                false,
            ),
            Some(fold) => {
                let state = tracker(&id, window, cx);
                let interaction = self.preview.unwrap_or(*state.read(cx));
                let hovered = interaction.hovered;
                let alpha = Fill::ghost(cx).sample(&id, interaction, true, window, cx);
                let lit = emphasis(&id, "lit", hovered, window, cx);
                let (title_ink, mark_ink) = inks(&colors, lit);
                let focus_handle = focus::handle(&id, window, cx);
                let focused = self.preview_focus || focus_handle.is_focused(window);
                let ring_visible = self.preview_focus || focus::is_visible(&focus_handle, window);
                let ring = focus::ring(&id, ring_visible, radius::TRACK, window, cx);

                let collapsed = fold.collapsed;
                let expanded = !collapsed;
                let count = collapsed.then(|| count(fold.hidden));
                let mut node = Node::new(self.id.clone(), Role::Button, self.label.clone())
                    .hovered(hovered)
                    .pressed(interaction.is_pressed())
                    .focused(focused)
                    .focus_visible(ring_visible)
                    .focusable(&focus_handle)
                    .expanded(expanded);
                node.description = count.clone();
                node.command = fold.command;

                let toggle = fold.on_toggle;
                let keys = toggle.clone().map(|toggle| {
                    let handle = focus_handle.clone();
                    move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                        if !handle.is_focused(window) {
                            return;
                        }
                        if let Some(open) = arrow(&event.keystroke.key, expanded) {
                            cx.stop_propagation();
                            toggle(open, window, cx);
                        }
                    }
                });

                let button = Control::new(id.clone())
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h(BAND.height())
                    .flex()
                    .items_end()
                    .justify_start()
                    .gap(space::XS)
                    .pl(session_row::LEAD)
                    .pr(space::SM)
                    .pb(session_row::HEADER_BOTTOM)
                    .rounded(radius::TRACK)
                    .bg(colors.wash(alpha))
                    .accessibility_label(self.label.clone())
                    .cursor_pointer()
                    .track_focus(&focus_handle)
                    .track_interaction(&state)
                    .when_some(toggle, |button, toggle| {
                        button.on_click(move |_, window, cx| toggle(!expanded, window, cx))
                    })
                    .when_some(keys, |button, keys| button.on_key_down(keys))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(size)
                            .line_height(line)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(title_ink)
                            .truncate()
                            .child(self.label.clone()),
                    )
                    .when_some(count, |button, count| {
                        button
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(size)
                                    .line_height(line)
                                    .font_weight(FontWeight::NORMAL)
                                    .font_features(tabular())
                                    .text_color(colors.text_secondary)
                                    .child(count),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .h(line)
                                    .flex()
                                    .items_center()
                                    .child(DisclosureMark::new("mark", false).color(mark_ink)),
                            )
                    })
                    .child(ring)
                    .automation(node);
                (button.into_any_element(), ring_visible)
            }
        };

        let action = self.action.map(|action| {
            // Keyboard focus only: a click on the action leaves none to keep.
            let action_focused = automation::focus_handle(window, &action.id)
                .is_some_and(|handle| focus::is_visible(&handle, window));
            let shown = shows_action(area_hovered, focus_visible, action_focused);
            let slot = div().flex_none().size(BAND.height());
            if !shown {
                return slot;
            }
            slot.child(
                IconButton::new(action.id, IconName::Plus, action.label)
                    .size(BAND)
                    .when_some(action.command, |button, command| button.command(command))
                    .on_click(move |event, window, cx| (action.on_click)(event, window, cx)),
            )
        });

        div()
            .id(area)
            .flex_none()
            .h(session_row::HEADER_HEIGHT)
            .flex()
            .items_end()
            .gap(space::HAIR)
            .pr(session_row::TRAIL)
            .track_interaction(&area_state)
            .child(title)
            .children(action)
    }
}
