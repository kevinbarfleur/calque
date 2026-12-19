//! The rows a person presses or reads: actions, navigation, choices, links
//! and label-value pairs (SET-16 to SET-19, SET-64).

use super::{IconTile, Place, frame, inner_ring, second_line, text_column};
use crate::automation::{Automation as _, Node, Role};
use crate::focus;
use crate::icon::{Face, Glyph, IconName};
use crate::interaction::{Fill, Interaction, TrackInteraction as _, tracker};
use crate::list_row::tabular;
use crate::loader::Loader;
use crate::motion;
use crate::theme::{ActiveTheme as _, Colors, Status};
use crate::tokens::{self, form, glyph};
use gpui_kit::base::Button as Control;
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, Hsla, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, Window, accesskit, div,
};
use std::marker::PhantomData;
use std::rc::Rc;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What a [`FormRow`] is, which sets its trailing part and its role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// A full-width action (SET-16); `danger` draws its title in the danger ink.
    Action { danger: bool },
    /// Opens a sub-page: a value and a chevron at its end (SET-17).
    Nav,
    /// A label and a value, read-only unless pressable (SET-18).
    Info,
    /// One option of a list, checked when chosen (SET-19).
    Choice { selected: bool },
    /// Opens a page or the help: an external-link glyph at its end (SET-64).
    Link,
}

impl RowKind {
    /// The node's role: a button for an action, a link for a link, a text
    /// for a read-only pair, and a row for the rest.
    pub fn role(self, pressable: bool) -> Role {
        match self {
            Self::Action { .. } => Role::Button,
            Self::Link => Role::Link,
            Self::Info if !pressable => Role::Text,
            Self::Nav | Self::Info | Self::Choice { .. } => Role::Row,
        }
    }

    /// The title's ink: the danger hue for a dangerous action, as a
    /// destructive menu entry's (PRM-25), and the primary text otherwise.
    pub fn title_ink(self, colors: &Colors) -> Hsla {
        match self {
            Self::Action { danger: true } => colors.hue(Status::Danger).solid,
            _ => colors.text,
        }
    }

    /// An action's title is medium, as a button's label (SET-16: 500).
    pub fn title_weight(self) -> FontWeight {
        match self {
            Self::Action { .. } => FontWeight::MEDIUM,
            _ => FontWeight::NORMAL,
        }
    }
}

/// The name the platform's accessibility layer reads for a row: a
/// navigation row's title, subtitle and value joined by ". " (SET-17), a
/// pressable pair as "label: value" (SET-18), otherwise the title.
pub fn spoken(
    kind: RowKind,
    pressable: bool,
    title: &str,
    subtitle: Option<&str>,
    value: Option<&str>,
) -> SharedString {
    match (kind, value) {
        (RowKind::Nav, _) => [Some(title), subtitle, value]
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(". ")
            .into(),
        (RowKind::Info, Some(value)) if pressable => format!("{title}: {value}").into(),
        _ => title.to_string().into(),
    }
}

/// A row of a section that is pressed or read. See the
/// [module documentation](super).
///
/// Each kind is its own type, so a kind's own options only exist on it:
/// [`ActionRow`], [`NavRow`], [`InfoRow`], [`ChoiceRow`] and [`LinkRow`].
#[derive(IntoElement)]
pub struct FormRow<K: Kind> {
    id: SharedString,
    title: SharedString,
    kind: RowKind,
    subtitle: Option<SharedString>,
    value: Option<SharedString>,
    leading: Option<AnyElement>,
    disabled: Option<SharedString>,
    busy: bool,
    command: Option<SharedString>,
    place: Place,
    preview: Option<Interaction>,
    preview_focus: bool,
    on_click: Option<ClickHandler>,
    marker: PhantomData<K>,
}

/// The kinds of [`FormRow`], as types.
pub mod kinds {
    /// What a [`FormRow`](super::FormRow) is.
    pub trait Kind: 'static {}

    pub struct Action;
    pub struct Nav;
    pub struct Info;
    pub struct Choice;
    pub struct Link;

    impl Kind for Action {}
    impl Kind for Nav {}
    impl Kind for Info {}
    impl Kind for Choice {}
    impl Kind for Link {}
}

use kinds::Kind;

/// A full-width action, such as "Reconnect" (SET-16).
pub type ActionRow = FormRow<kinds::Action>;
/// A row that opens a sub-page (SET-17).
pub type NavRow = FormRow<kinds::Nav>;
/// A read-only label and its value, pressable to act on it (SET-18).
pub type InfoRow = FormRow<kinds::Info>;
/// One option of a list, checked when chosen (SET-19).
pub type ChoiceRow = FormRow<kinds::Choice>;
/// A row that opens a page or the help (SET-64).
pub type LinkRow = FormRow<kinds::Link>;

impl<K: Kind> FormRow<K> {
    fn with_kind(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        kind: RowKind,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            kind,
            subtitle: None,
            value: None,
            leading: None,
            disabled: None,
            busy: false,
            command: None,
            place: Place::Only,
            preview: None,
            preview_focus: false,
            on_click: None,
            marker: PhantomData,
        }
    }
}

impl ActionRow {
    /// `id` is the automation id, a dotted path derived from data; `title`
    /// is drawn and names the action.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self::with_kind(id, title, RowKind::Action { danger: false })
    }

    /// Draws the title in the danger ink: the action removes or ends
    /// something.
    pub fn danger(mut self) -> Self {
        self.kind = RowKind::Action { danger: true };
        self
    }
}

impl NavRow {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self::with_kind(id, title, RowKind::Nav)
    }

    /// A short value before the chevron in tabular figures, such as a count
    /// (SET-17).
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }
}

impl InfoRow {
    /// With [`Self::on_click`] the row is pressable, such as to copy the
    /// value; without it, it is text.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        let mut row = Self::with_kind(id, label, RowKind::Info);
        row.value = Some(value.into());
        row
    }
}

impl ChoiceRow {
    /// `selected` checks the option.
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        selected: bool,
    ) -> Self {
        Self::with_kind(id, title, RowKind::Choice { selected })
    }
}

impl LinkRow {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self::with_kind(id, title, RowKind::Link)
    }
}

impl<K: Kind> FormRow<K> {
    /// A line under the title, such as what a sub-page holds.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// What leads the row, such as a status dot. Display only.
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(element.into_any_element());
        self
    }

    /// A tile carrying `face` leads the row (SET-25).
    pub fn icon(self, face: impl Into<Face>) -> Self {
        self.leading(IconTile::new(face))
    }

    /// Disables the row, saying why in its second line.
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.disabled = Some(reason.into());
        self
    }

    /// Reports that what the row started runs: it takes no click and shows
    /// a loader at its end (SET-32: refreshing shows its progress).
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// The id of the command the row runs, from the application's command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Where the row sits in its card. A [`super::FormSection`] sets it.
    pub fn place(mut self, place: Place) -> Self {
        self.place = place;
        self
    }

    /// Draws the row in a pointer state, for the gallery.
    pub fn preview(mut self, interaction: Interaction) -> Self {
        self.preview = Some(interaction);
        self
    }

    /// Draws the row with keyboard focus, for the gallery.
    pub fn preview_focus(mut self) -> Self {
        self.preview_focus = true;
        self
    }

    /// Whether the row is a control: every kind but a read-only pair.
    fn pressable(&self) -> bool {
        self.kind != RowKind::Info
            || self.on_click.is_some()
            || self.preview.is_some()
            || self.preview_focus
    }

    /// The part at the row's end: a loader while busy, else the kind's own.
    fn trailing(&self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let loader = || {
            Loader::new(format!("{}.loader", self.id))
                .size(glyph::MD)
                .into_any_element()
        };
        let value = |value: &SharedString| {
            let (size, line) = form::ROW_TITLE;
            div()
                .flex_none()
                .text_size(size)
                .line_height(line)
                .font_features(tabular())
                .text_color(colors.text_secondary)
                .child(value.clone())
                .into_any_element()
        };
        let mark =
            |name: IconName, size, ink| Glyph::MENU.at(size).icon(name, ink).into_any_element();
        match self.kind {
            RowKind::Action { .. } => self.busy.then(loader),
            RowKind::Info => match (&self.value, self.busy) {
                (_, true) => Some(loader()),
                (Some(text), false) => Some(value(text)),
                (None, false) => None,
            },
            RowKind::Nav => {
                let lead = if self.busy {
                    Some(loader())
                } else {
                    self.value.as_ref().map(value)
                };
                let chevron = mark(IconName::ChevronRight, glyph::XS, colors.text_tertiary);
                Some(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(form::ROW_GAP)
                        .children(lead)
                        .child(chevron)
                        .into_any_element(),
                )
            }
            RowKind::Link => Some(if self.busy {
                loader()
            } else {
                mark(IconName::ExternalLink, glyph::XS, colors.text_tertiary)
            }),
            RowKind::Choice { selected } => {
                if self.busy {
                    return Some(loader());
                }
                // The check fades in and out; its slot stays, so a title
                // keeps its width whichever option is chosen.
                let shown = transition(
                    (id, "check"),
                    if selected { 1. } else { 0. },
                    motion::state_color(),
                    window,
                    cx,
                );
                let check = Glyph::CHECK
                    .at(glyph::SM)
                    .icon(IconName::Check, colors.text);
                Some(
                    div()
                        .flex_none()
                        .size(glyph::SM)
                        .opacity(shown)
                        .when(shown > 0., |slot| slot.child(check))
                        .into_any_element(),
                )
            }
        }
    }
}

impl<K: Kind> RenderOnce for FormRow<K> {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.theme().colors;
        let id = ElementId::Name(self.id.clone());
        let enabled = self.disabled.is_none();
        let pressable = self.pressable();
        let dim = transition(
            (id.clone(), "opacity"),
            if enabled {
                1.
            } else {
                tokens::DISABLED_OPACITY
            },
            motion::state_color(),
            window,
            cx,
        );
        let second = second_line(None, self.disabled.as_ref(), self.subtitle.as_ref());
        let description = second.as_ref().map(|line| line.text.clone());
        let trailing = self.trailing(window, cx);
        let mut parts = Vec::with_capacity(3);
        if let Some(leading) = self.leading.take() {
            parts.push(
                div()
                    .flex_none()
                    .opacity(dim)
                    .child(leading)
                    .into_any_element(),
            );
        }
        parts.push(text_column(
            self.title.clone(),
            self.kind.title_ink(&colors),
            self.kind.title_weight(),
            dim,
            second,
            &colors,
        ));
        if let Some(trailing) = trailing {
            parts.push(
                div()
                    .flex_none()
                    .opacity(dim)
                    .child(trailing)
                    .into_any_element(),
            );
        }

        let role = self.kind.role(pressable);
        if !pressable {
            let mut node = Node::new(self.id, role, self.title)
                .disabled(!enabled)
                .busy(self.busy);
            node.value = self.value;
            node.description = description;
            return frame(div().w_full(), self.place)
                .children(parts)
                .automation(node)
                .into_any_element();
        }

        let state = tracker(&id, window, cx);
        let interaction = self.preview.unwrap_or(*state.read(cx));
        // A busy row rests: it answers no pointer until its work ends.
        let live = enabled && !self.busy;
        let alpha = Fill::ghost(cx).sample(&id, interaction, live, window, cx);
        let focus_handle = focus::handle(&id, window, cx);
        let ring_visible = self.preview_focus || focus::is_visible(&focus_handle, window);
        let ring = inner_ring(&id, ring_visible, window, cx);
        let selected = matches!(self.kind, RowKind::Choice { selected: true });
        let spoken = spoken(
            self.kind,
            pressable,
            &self.title,
            self.subtitle.as_deref(),
            self.value.as_deref(),
        );
        let mut node = Node::new(self.id, role, self.title)
            .hovered(live && interaction.hovered)
            .pressed(live && interaction.is_pressed())
            .focused(self.preview_focus || focus_handle.is_focused(window))
            .focus_visible(ring_visible)
            .focusable(&focus_handle)
            .selected(selected)
            .disabled(!enabled)
            .busy(self.busy);
        node.value = self.value;
        node.description = description;
        node.command = self.command;

        frame(Control::new(id), self.place)
            .relative()
            .w_full()
            .flex_none()
            .bg(colors.wash(alpha))
            .accessibility_label(spoken)
            .when(self.kind == RowKind::Link, |control| {
                control.role(accesskit::Role::Link)
            })
            .selected(selected)
            .disabled(!enabled)
            .track_focus(&focus_handle)
            .when(live, |control| {
                control.cursor_pointer().track_interaction(&state)
            })
            .when_some(self.on_click.filter(|_| live), |control, handler| {
                control.on_click(move |event, window, cx| handler(event, window, cx))
            })
            .children(parts)
            .child(ring)
            .automation(node)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_takes_its_role() {
        assert_eq!(RowKind::Action { danger: true }.role(true), Role::Button);
        assert_eq!(RowKind::Nav.role(true), Role::Row);
        assert_eq!(RowKind::Choice { selected: false }.role(true), Role::Row);
        assert_eq!(RowKind::Link.role(true), Role::Link);
        assert_eq!(RowKind::Info.role(false), Role::Text);
        assert_eq!(RowKind::Info.role(true), Role::Row);
    }

    #[test]
    fn a_dangerous_action_takes_the_danger_ink_and_actions_read_medium() {
        for colors in [Colors::dark(), Colors::light()] {
            let danger = RowKind::Action { danger: true };
            assert_eq!(danger.title_ink(&colors), colors.hue(Status::Danger).solid);
            assert_eq!(
                RowKind::Action { danger: false }.title_ink(&colors),
                colors.text
            );
            assert_eq!(RowKind::Nav.title_ink(&colors), colors.text);
        }
        assert_eq!(
            RowKind::Action { danger: false }.title_weight(),
            FontWeight::MEDIUM
        );
        assert_eq!(
            RowKind::Choice { selected: true }.title_weight(),
            FontWeight::NORMAL
        );
    }

    #[test]
    fn the_platform_hears_a_navigation_row_whole_and_a_pressable_pair_joined() {
        assert_eq!(
            spoken(
                RowKind::Nav,
                true,
                "Models",
                Some("Visible in the picker"),
                Some("12")
            ),
            "Models. Visible in the picker. 12"
        );
        assert_eq!(
            spoken(RowKind::Nav, true, "Models", None, Some("12")),
            "Models. 12"
        );
        assert_eq!(
            spoken(RowKind::Nav, true, "Models", Some(""), None),
            "Models"
        );
        assert_eq!(
            spoken(RowKind::Info, true, "Version", None, Some("2.0.1")),
            "Version: 2.0.1"
        );
        assert_eq!(
            spoken(RowKind::Info, false, "Version", None, Some("2.0.1")),
            "Version"
        );
        assert_eq!(
            spoken(
                RowKind::Action { danger: false },
                true,
                "Reconnect",
                Some("x"),
                None
            ),
            "Reconnect"
        );
    }

    #[test]
    fn each_type_builds_its_kind() {
        assert_eq!(
            ActionRow::new("a", "Remove").danger().kind,
            RowKind::Action { danger: true }
        );
        assert_eq!(
            ActionRow::new("a", "Reconnect").kind,
            RowKind::Action { danger: false }
        );
        assert_eq!(NavRow::new("n", "Models").kind, RowKind::Nav);
        assert_eq!(
            ChoiceRow::new("c", "Dark", true).kind,
            RowKind::Choice { selected: true }
        );
        assert_eq!(LinkRow::new("l", "Help").kind, RowKind::Link);
        let info = InfoRow::new("v", "Version", "2.0");
        assert_eq!(
            (info.kind, info.value.as_deref()),
            (RowKind::Info, Some("2.0"))
        );
    }

    #[test]
    fn a_read_only_pair_is_no_control_until_it_can_be_pressed() {
        assert!(!InfoRow::new("v", "Version", "2.0").pressable());
        assert!(
            InfoRow::new("v", "Version", "2.0")
                .on_click(|_, _, _| {})
                .pressable()
        );
        assert!(NavRow::new("n", "Models").pressable());
        assert!(ChoiceRow::new("c", "Dark", false).pressable());
    }
}
