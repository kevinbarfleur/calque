//! A select: a field-like trigger showing the current choice, which opens a
//! menu of the options (SH-44, SET-21, DSH-33, COD-04).
//!
//! # Anatomy
//!
//! A trigger 26 px high, radius 6, 8 px from its text to either side, on the
//! plate wash: the current option's title at 13 px, weight 500, on one line
//! and cut with an ellipsis, then 6 px on a 13 px chevron in the tertiary
//! text colour. It sizes to its content, or fills its row when stretched
//! (SET-21, COD-04).
//!
//! The [menu](crate::menu) hangs 6 px below the trigger and is at least as
//! wide as it. Under a section title naming the field, one entry per option:
//! a check on the current one, the option's subtitle under its title, and an
//! option that cannot be chosen dimmed with its reason (SH-46, PRM-25).
//!
//! With one option or none, or disabled, the select reads as plain text at
//! the same height and padding, with no plate and no chevron: there is
//! nothing to choose (SH-44, DSH-33).
//!
//! # States
//!
//! - Hover and pressed: the plate deepens on the system's timing.
//! - Expanded: while its menu shows, the trigger rests on its pressed plate.
//! - Focus: a ring around the trigger, for keyboard focus only. The keyboard
//!   comes back to the trigger when the menu closes.
//! - Unanswered: no option is current. The trigger shows its placeholder in
//!   the tertiary text colour and the menu opens with no check.
//! - Busy, while the options load: the trigger rests and takes no click, and
//!   after the loader's delay a loader crossfades in over the chevron.
//! - Disabled, a single option, no option: the plain text above.
//!
//! # Keys
//!
//! Space, Enter, Down and Up on the trigger open the menu on the current
//! option. The menu's keys follow: Down and Up move and wrap, Home and End
//! reach the ends, typing a title's first letters finds it, Enter or Space
//! chooses, Escape and Tab close it. Choosing the current option again
//! changes nothing (SET-21).
//!
//! # Motion
//!
//! The menu's: a 120 ms fade with 4 px of travel toward the trigger (MOT-25),
//! the travel dropped under reduced motion. The trigger's plate follows the
//! pointer on the system's hover timing.
//!
//! # Automation
//!
//! The trigger is a `select` node with the select's id, named by the field's
//! label, with the current option's title as its value, expanded while the
//! menu shows, and hovered, pressed, focused, focus-visible, busy and the
//! command it runs; the plain text form is the same node, disabled. The menu
//! is the `menu` node `<id>.menu`, its title `<id>.menu.section.options` and
//! its options `<id>.menu.item.<key>`, checked or disabled. Once shown, the
//! loader is `<id>.loader`. The platform's accessibility layer hears a combo
//! box named by the label, with the current option as its value.

#[cfg(test)]
mod tests;

use crate::automation::{Automation as _, Node, Role};
use crate::button;
use crate::focus;
use crate::icon::{Glyph, IconName};
use crate::interaction::{Fill, TrackInteraction as _, child_id, tracker};
use crate::menu::{Action, Menu, MenuItem};
use crate::overlay::{Anchor, Placement, Side};
use crate::theme::ActiveTheme as _;
use crate::tokens::{glyph, radius, select as geometry, text};
use gpui_kit::base::Button as Control;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, ClickEvent, ElementId, Entity, FontWeight, Global, InteractiveElement as _, IntoElement,
    KeyBinding, ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, accesskit, actions, div,
};
use std::rc::Rc;

/// The key context of a select's trigger holding the keyboard.
pub const CONTEXT: &str = "SelectTrigger";

/// What a select shows while no option is current, unless its owner says
/// otherwise: the reference's word for a choice with no selection (16b,
/// `NativeChoice.ios.tsx`).
pub const PLACEHOLDER: &str = "Choose";

actions!(select, [OpenMenu]);

/// Marks an application whose select keys are bound.
struct KeysBound;

impl Global for KeysBound {}

/// Binds the trigger's keys, once per application. The select binds them as
/// it draws, so an application, a test or the gallery needs no setup. Space
/// and Enter need no binding: they click the trigger.
fn bind_keys(cx: &mut App) {
    if cx.has_global::<KeysBound>() {
        return;
    }
    cx.set_global(KeysBound);
    let context = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("down", OpenMenu, context),
        KeyBinding::new("up", OpenMenu, context),
        KeyBinding::new("alt-down", OpenMenu, context),
    ]);
}

type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// One option of a select.
#[derive(Clone)]
pub struct SelectOption {
    key: SharedString,
    title: SharedString,
    subtitle: Option<SharedString>,
    disabled: Option<SharedString>,
}

impl SelectOption {
    /// `key`, stable data such as a repository's path, names the option in
    /// ids and in [`Select::on_change`]; `title` is drawn.
    pub fn new(key: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            subtitle: None,
            disabled: None,
        }
    }

    /// A second line under the title in the menu.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// An option that cannot be chosen now, dimmed with `reason` under it.
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.disabled = Some(reason.into());
        self
    }

    /// The option's key, for a settings row that reads its options.
    pub(crate) fn key(&self) -> &SharedString {
        &self.key
    }

    pub(crate) fn title(&self) -> &SharedString {
        &self.title
    }

    pub(crate) fn subtitle_text(&self) -> Option<&SharedString> {
        self.subtitle.as_ref()
    }
}

impl<K: Into<SharedString>, T: Into<SharedString>> From<(K, T)> for SelectOption {
    fn from((key, title): (K, T)) -> Self {
        Self::new(key, title)
    }
}

/// Whether the menu shows, and where the trigger was last laid out.
#[derive(Default)]
struct SelectState {
    open: bool,
    anchor: Anchor,
}

fn set_open(state: &Entity<SelectState>, open: bool, cx: &mut App) {
    state.update(cx, |state, cx| {
        if state.open != open {
            state.open = open;
            cx.notify();
        }
    });
}

#[derive(IntoElement)]
pub struct Select {
    id: SharedString,
    label: SharedString,
    options: Vec<SelectOption>,
    selected: Option<SharedString>,
    placeholder: SharedString,
    disabled: bool,
    busy: bool,
    stretch: bool,
    command: Option<SharedString>,
    on_change: Option<ChangeHandler>,
}

impl Select {
    /// `id` is the automation id and `label` names the field: the trigger's
    /// accessible name and the menu's title. Each option is a
    /// [`SelectOption`] or a `(key, title)` pair.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SelectOption>>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected: None,
            placeholder: PLACEHOLDER.into(),
            disabled: false,
            busy: false,
            stretch: false,
            command: None,
            on_change: None,
        }
    }

    /// The key of the current option; none leaves the select unanswered.
    pub fn selected(mut self, key: impl Into<SharedString>) -> Self {
        self.selected = Some(key.into());
        self
    }

    /// What the trigger shows while no option is current.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Shows the current option as plain text that cannot be changed.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the options as loading: the trigger takes no click and shows a
    /// loader once the loader's delay has passed.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// Fills the row, as the trigger of a settings row or a picker row does.
    pub fn stretch(mut self, stretch: bool) -> Self {
        self.stretch = stretch;
        self
    }

    /// The id of the command the trigger runs, from the application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Asked with the key of an option chosen while another one, or none,
    /// was current.
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// The menu's entries: the options under a title naming the field, the
    /// current one checked. Choosing the current one asks nothing.
    fn items(&self) -> Vec<MenuItem> {
        let entries = self
            .options
            .iter()
            .map(|option| {
                let current = self.selected.as_ref() == Some(&option.key);
                let mut action =
                    Action::new(option.key.clone(), option.title.clone()).checked(current);
                if let Some(subtitle) = &option.subtitle {
                    action = action.subtitle(subtitle.clone());
                }
                if let Some(reason) = &option.disabled {
                    action = action.disabled(reason.clone());
                }
                if let Some(command) = &self.command {
                    action = action.command(command.clone());
                }
                if let Some(change) = self.on_change.clone().filter(|_| !current) {
                    let key = option.key.clone();
                    action = action.on_select(move |window, cx| change(&key, window, cx));
                }
                action.into()
            })
            .collect();
        vec![MenuItem::section(
            "options",
            Some(self.label.clone()),
            entries,
        )]
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        bind_keys(cx);
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let state =
            window.use_keyed_state(child_id(&id, "select"), cx, |_, _| SelectState::default());
        let value = self
            .selected
            .as_ref()
            .and_then(|key| self.options.iter().find(|option| &option.key == key))
            .map(|option| option.title.clone());
        let shown = value.clone().unwrap_or_else(|| self.placeholder.clone());
        let ink = if value.is_some() {
            colors.text
        } else {
            colors.text_tertiary
        };
        let (size, line) = text::BODY;
        let stretch = self.stretch;

        if self.disabled || self.options.len() < 2 {
            // Nothing to choose: plain text, and no menu left open.
            set_open(&state, false, cx);
            let mut node = Node::new(self.id.clone(), Role::Select, self.label.clone())
                .disabled(true)
                .busy(self.busy);
            node.value = value;
            return div()
                .id(id)
                .flex()
                .items_center()
                .min_w_0()
                .map(|plain| {
                    if stretch {
                        plain.w_full()
                    } else {
                        plain.flex_none()
                    }
                })
                .h(geometry::HEIGHT)
                .px(geometry::PADDING_X)
                .text_size(size)
                .line_height(line)
                .font_weight(FontWeight::MEDIUM)
                .text_color(ink)
                .child(div().min_w_0().truncate().child(shown))
                .automation(node)
                .into_any_element();
        }

        let (open, anchor) = {
            let state = state.read(cx);
            (state.open, state.anchor.clone())
        };
        let pointer = tracker(&id, window, cx);
        let interaction = *pointer.read(cx);
        // A busy select rests: it answers no pointer until its options load.
        let live = !self.busy;
        let fill = if open {
            Fill::fixed(colors.state.plate_pressed)
        } else {
            Fill::plate(cx)
        };
        let plate = fill.sample(&id, interaction, live, window, cx);
        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = focus::is_visible(&focus_handle, window);
        let ring = focus::ring(&id, ring_visible, radius::CONTROL, window, cx);
        let busy = self.busy.then(|| {
            let loader_id: SharedString = format!("{}.loader", self.id).into();
            let shown = button::busy_reveal(&loader_id, window, cx);
            (loader_id, shown)
        });
        let chevron = Glyph::MENU
            .at(glyph::SM)
            .icon(IconName::ChevronDown, colors.text_tertiary)
            .into_any_element();
        let chevron = button::glyph_slot(chevron, glyph::SM, busy, colors.text_tertiary);

        let mut node = Node::new(self.id.clone(), Role::Select, self.label.clone())
            .hovered(live && interaction.hovered)
            .pressed(live && interaction.is_pressed())
            .focus(&focus_handle, window)
            .expanded(open)
            .busy(self.busy);
        node.value = value;
        node.command = self.command.clone();

        let menu = Menu::new(child_id(&id, "menu"))
            .open(open)
            .content(
                format!("{}.menu", self.id),
                self.label.clone(),
                self.items(),
            )
            .anchor(&anchor)
            .placement(Placement::new(Side::Bottom))
            .trigger(self.id.clone())
            .on_close({
                let state = state.clone();
                move |_, _, cx| set_open(&state, false, cx)
            });
        // At least as wide as the trigger, as a native select's list is.
        let menu = match anchor.bounds() {
            Some(bounds) => menu.min_width(bounds.size.width),
            None => menu,
        };
        let toggle = {
            let state = state.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                let open = !state.read(cx).open;
                set_open(&state, open, cx);
            }
        };
        let open_menu = {
            let state = state.clone();
            move |_: &OpenMenu, _: &mut Window, cx: &mut App| set_open(&state, true, cx)
        };

        let trigger = Control::new(id)
            .relative()
            .justify_between()
            .min_w_0()
            .map(|trigger| {
                if stretch {
                    trigger.flex_1()
                } else {
                    trigger.flex_none()
                }
            })
            .h(geometry::HEIGHT)
            .px(geometry::PADDING_X)
            .gap(geometry::GAP)
            .rounded(radius::CONTROL)
            .bg(colors.wash(plate))
            .text_size(size)
            .font_weight(FontWeight::MEDIUM)
            .text_color(ink)
            .role(accesskit::Role::ComboBox)
            .aria_expanded(open)
            .aria_value(shown.clone())
            .accessibility_label(self.label.clone())
            .selected(open)
            .track_focus(&focus_handle)
            .key_context(CONTEXT)
            .when(live, |trigger| {
                trigger
                    .cursor_pointer()
                    .track_interaction(&pointer)
                    .on_click(toggle)
                    .on_action(open_menu)
            })
            .child(div().min_w_0().truncate().child(shown))
            .child(chevron)
            .child(ring)
            .child(anchor.measure())
            .automation(node);

        div()
            .flex()
            .min_w_0()
            .map(|field| {
                if stretch {
                    field.w_full()
                } else {
                    field.flex_none()
                }
            })
            .child(trigger)
            .child(menu)
            .into_any_element()
    }
}
