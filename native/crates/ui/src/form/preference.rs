//! Preference rows: a setting's label on the left and its control on the
//! right, drawn and driven as one unit (SET-20, SET-23, PRM-45, PRM-49).

use super::{SecondLine, second_line};
use crate::automation::{self, Automation as _, Node, Role};
use crate::interaction::{Interaction, TrackInteraction as _, tracker};
use crate::loader::Loader;
use crate::motion;
use crate::select::{OpenMenu, Select, SelectOption};
use crate::theme::ActiveTheme as _;
use crate::toggle::Toggle;
use crate::tokens::{self, form, glyph, space};
use gpui_kit::base::motion::transition;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Div, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div,
};
use std::rc::Rc;

/// What a press on a setting's label does.
type Activate = Rc<dyn Fn(&mut Window, &mut App)>;

/// The width of a preference's select: the longest option's title in
/// characters, at least [`form::SELECT_FLOOR`], times 7.5 px, plus 46 px for
/// the trigger's padding and chevron, held between 126 and 220 px (SET-20).
pub fn select_width(longest: usize) -> Pixels {
    let characters = longest.max(form::SELECT_FLOOR) as f32;
    (form::SELECT_PER_CHARACTER * characters + form::SELECT_CHROME)
        .max(form::SELECT_MIN)
        .min(form::SELECT_MAX)
}

/// The option a preference shows: the one whose key is `selected`, else the
/// first, as the reference falls back when none is marked (SET-20).
pub fn current_option<'a>(
    options: &'a [SelectOption],
    selected: Option<&SharedString>,
) -> Option<&'a SelectOption> {
    selected
        .and_then(|key| options.iter().find(|option| option.key() == key))
        .or_else(|| options.first())
}

/// Gives the keyboard to the control with this automation id, as the last
/// frame drew it. A control that is not drawn, or takes no keyboard, is
/// left alone.
fn focus_control(control: &str, window: &mut Window, cx: &mut App) {
    if let Some(handle) = automation::focus_handle(window, control) {
        handle.focus(window, cx);
    }
}

/// What a preference row draws besides its control.
struct Setting {
    /// The setting's id: the control's own for a switch or a select, the
    /// row's for another control. The label is `<id>.label`.
    id: SharedString,
    title: SharedString,
    second: Option<SecondLine>,
    enabled: bool,
    busy: bool,
    /// Whether the row draws the busy loader; a select draws its own.
    loader: bool,
    invalid: bool,
}

impl Setting {
    fn label_name(&self) -> SharedString {
        format!("{}.label", self.id).into()
    }

    fn label_id(&self) -> ElementId {
        ElementId::Name(self.label_name())
    }

    /// The row: the label side, which takes presses for the control when
    /// `activate` is given, then the control, with a loader before it while
    /// busy. The label side holds the row's padding, so a press anywhere
    /// left of the control reaches it.
    fn row(
        self,
        control: AnyElement,
        activate: Option<Activate>,
        pointer: Option<Entity<Interaction>>,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let colors = cx.theme().colors;
        let label_id = self.label_id();
        let dim = transition(
            (label_id.clone(), "opacity"),
            if self.enabled {
                1.
            } else {
                tokens::DISABLED_OPACITY
            },
            motion::state_color(),
            window,
            cx,
        );
        let mut node = Node::new(self.label_name(), Role::Text, self.title.clone())
            .disabled(!self.enabled)
            .busy(self.busy)
            .invalid(self.invalid);
        node.description = self.second.as_ref().map(|line| line.text.clone());
        let (title_size, title_line) = form::ROW_TITLE;
        let (detail_size, detail_line) = form::ROW_DETAIL;
        let label = div()
            .id(label_id)
            .flex_1()
            .min_w_0()
            .self_stretch()
            .flex()
            .flex_col()
            .justify_center()
            .gap(form::LINE_GAP)
            .pl(form::ROW_PADDING_X)
            .py(form::ROW_PADDING_Y)
            .child(
                div()
                    .text_size(title_size)
                    .line_height(title_line)
                    .text_color(colors.text)
                    .opacity(dim)
                    .truncate()
                    .child(self.title),
            )
            .when_some(self.second, |label, second| {
                label.child(
                    div()
                        .text_size(detail_size)
                        .line_height(detail_line)
                        .text_color(second.kind.ink(&colors))
                        .when(!second.kind.wraps(), |line| line.truncate())
                        .child(second.text),
                )
            })
            .when_some(pointer, |label, pointer| label.track_interaction(&pointer))
            .when_some(activate, |label, activate| {
                label
                    .cursor_pointer()
                    .on_click(move |_, window, cx| activate(window, cx))
            })
            .automation(node);
        let loader = (self.busy && self.loader).then(|| {
            Loader::new(format!("{}.loader", self.id))
                .size(glyph::MD)
                .into_any_element()
        });
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(form::PREFERENCE_GAP)
            .min_h(form::ROW_HEIGHT)
            .child(label)
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(space::MD)
                    .pr(form::ROW_PADDING_X)
                    .py(form::ROW_PADDING_Y)
                    .children(loader)
                    .child(control),
            )
    }
}

type SwitchHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// A setting that is on or off: its label, and a switch named by it (SET-23).
/// See the [module documentation](super).
#[derive(IntoElement)]
pub struct SwitchRow {
    id: SharedString,
    title: SharedString,
    checked: bool,
    subtitle: Option<SharedString>,
    disabled: Option<SharedString>,
    error: Option<SharedString>,
    busy: bool,
    command: Option<SharedString>,
    on_change: Option<SwitchHandler>,
}

impl SwitchRow {
    /// `id` is the switch's automation id, the setting's node; `title`
    /// names the setting, drawn on the left and read as the switch's name.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>, checked: bool) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            checked,
            subtitle: None,
            disabled: None,
            error: None,
            busy: false,
            command: None,
            on_change: None,
        }
    }

    /// A line under the label saying what the setting does.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Disables the setting, saying why under its label.
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.disabled = Some(reason.into());
        self
    }

    /// Reports a value that was refused, such as a write that failed; the
    /// message takes the line under the label.
    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    /// Reports a pending write: a loader shows before the switch, which
    /// takes no change until it ends.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Asked with the value the setting is flipped to, from the switch or
    /// from its label.
    pub fn on_change(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for SwitchRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let enabled = self.disabled.is_none();
        let live = enabled && !self.busy;
        let setting = Setting {
            id: self.id.clone(),
            title: self.title.clone(),
            second: second_line(
                self.error.as_ref(),
                self.disabled.as_ref(),
                self.subtitle.as_ref(),
            ),
            enabled,
            busy: self.busy,
            loader: true,
            invalid: self.error.is_some(),
        };
        // The pointer over the label lights the switch: the two are one control.
        let pointer = tracker(&setting.label_id(), window, cx);
        let over_label = *pointer.read(cx);
        let handler = self.on_change.filter(|_| live);
        let mut toggle = Toggle::new(self.id.clone(), self.title, self.checked).disabled(!enabled);
        if live && over_label.hovered {
            toggle = toggle.preview(over_label);
        }
        if let Some(command) = self.command {
            toggle = toggle.command(command);
        }
        if let Some(handler) = handler.clone() {
            toggle = toggle.on_change(move |on, window, cx| handler(on, window, cx));
        }
        let activate = handler.map(|handler| {
            let (id, checked) = (self.id, self.checked);
            Rc::new(move |window: &mut Window, cx: &mut App| {
                focus_control(&id, window, cx);
                handler(!checked, window, cx);
            }) as Activate
        });
        let pointer = live.then_some(pointer);
        setting.row(toggle.into_any_element(), activate, pointer, window, cx)
    }
}

type SelectHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A setting with a few values: its label, the chosen option's subtitle
/// under it, and a select on the right (SET-20). See the
/// [module documentation](super).
#[derive(IntoElement)]
pub struct SelectRow {
    id: SharedString,
    title: SharedString,
    options: Vec<SelectOption>,
    selected: Option<SharedString>,
    subtitle: Option<SharedString>,
    disabled: Option<SharedString>,
    error: Option<SharedString>,
    busy: bool,
    command: Option<SharedString>,
    on_change: Option<SelectHandler>,
}

impl SelectRow {
    /// `id` is the select's automation id, the setting's node; `title`
    /// names the setting, drawn on the left and read as the select's name.
    /// Each option is a [`SelectOption`] or a `(key, title)` pair.
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SelectOption>>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            options: options.into_iter().map(Into::into).collect(),
            selected: None,
            subtitle: None,
            disabled: None,
            error: None,
            busy: false,
            command: None,
            on_change: None,
        }
    }

    /// The key of the current option. Without one, or with a key no option
    /// has, the first option shows (SET-20).
    pub fn selected(mut self, key: impl Into<SharedString>) -> Self {
        self.selected = Some(key.into());
        self
    }

    /// A line under the label in place of the chosen option's subtitle.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Disables the setting, saying why under its label; the value shows as
    /// plain text.
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.disabled = Some(reason.into());
        self
    }

    /// Reports a value that was refused; the message takes the line under
    /// the label.
    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    /// Marks the options as loading: the select takes no press and shows a
    /// loader (see [`Select::busy`]).
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Asked with the key of an option chosen while another was current;
    /// choosing the current one asks nothing (SET-21).
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for SelectRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let enabled = self.disabled.is_none();
        let current = current_option(&self.options, self.selected.as_ref());
        let key = current.map(|option| option.key().clone());
        let shown_subtitle = self
            .subtitle
            .clone()
            .or_else(|| current.and_then(|option| option.subtitle_text().cloned()));
        let setting = Setting {
            id: self.id.clone(),
            title: self.title.clone(),
            second: second_line(
                self.error.as_ref(),
                self.disabled.as_ref(),
                shown_subtitle.as_ref(),
            ),
            enabled,
            busy: self.busy,
            loader: false,
            invalid: self.error.is_some(),
        };
        // A select with fewer than two options reads as plain text: there
        // is nothing to open (SET-20), and the label opens nothing either.
        let choosing = enabled && self.options.len() >= 2;
        let longest = self
            .options
            .iter()
            .map(|option| option.title().chars().count())
            .max()
            .unwrap_or(0);
        let mut select = Select::new(self.id.clone(), self.title, self.options)
            .disabled(!enabled)
            .busy(self.busy)
            .stretch(choosing);
        if let Some(key) = key {
            select = select.selected(key);
        }
        if let Some(command) = self.command {
            select = select.command(command);
        }
        if let Some(handler) = self.on_change {
            select = select.on_change(move |key, window, cx| handler(key, window, cx));
        }
        let control = if choosing {
            div()
                .w(select_width(longest))
                .child(select)
                .into_any_element()
        } else {
            select.into_any_element()
        };
        let activate = (choosing && !self.busy).then(|| {
            let id = self.id;
            // The label opens the menu as a press on the trigger does, and
            // leaves the keyboard on the trigger.
            Rc::new(move |window: &mut Window, cx: &mut App| {
                if let Some(handle) = automation::focus_handle(window, &id) {
                    handle.focus(window, cx);
                    handle.dispatch_action(&OpenMenu, window, cx);
                }
            }) as Activate
        });
        setting.row(control, activate, None, window, cx)
    }
}

/// A setting with any other control, such as a text field or a segmented
/// control (PRM-42, PRM-49). See the [module documentation](super).
#[derive(IntoElement)]
pub struct PreferenceRow {
    id: SharedString,
    title: SharedString,
    control: AnyElement,
    labels: Option<SharedString>,
    subtitle: Option<SharedString>,
    disabled: Option<SharedString>,
    error: Option<SharedString>,
    busy: bool,
}

impl PreferenceRow {
    /// `id` is the row's automation id, under which the label is
    /// `<id>.label`; `title` names the setting. The caller builds `control`
    /// and names it by the same title.
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        control: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            control: control.into_any_element(),
            labels: None,
            subtitle: None,
            disabled: None,
            error: None,
            busy: false,
        }
    }

    /// The automation id of the control the label stands for: a press on
    /// the label gives it the keyboard, as a form label does.
    pub fn labels(mut self, control: impl Into<SharedString>) -> Self {
        self.labels = Some(control.into());
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Marks the setting disabled, saying why under its label. The caller
    /// disables its control.
    pub fn disabled(mut self, reason: impl Into<SharedString>) -> Self {
        self.disabled = Some(reason.into());
        self
    }

    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    /// Reports a pending write: a loader shows before the control.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }
}

impl RenderOnce for PreferenceRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let enabled = self.disabled.is_none();
        let setting = Setting {
            id: self.id,
            title: self.title,
            second: second_line(
                self.error.as_ref(),
                self.disabled.as_ref(),
                self.subtitle.as_ref(),
            ),
            enabled,
            busy: self.busy,
            loader: true,
            invalid: self.error.is_some(),
        };
        let activate = self.labels.filter(|_| enabled).map(|control| {
            Rc::new(move |window: &mut Window, cx: &mut App| {
                focus_control(&control, window, cx);
            }) as Activate
        });
        setting.row(self.control, activate, None, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::px;

    #[test]
    fn the_select_grows_with_its_longest_option_between_its_bounds() {
        // SET-20: min(220, max(126, max(n, 8) x 7.5 + 46)).
        assert_eq!(select_width(0), px(126.));
        assert_eq!(select_width(8), px(126.));
        assert_eq!(select_width(10), px(126.));
        assert_eq!(select_width(11), px(128.5));
        assert_eq!(select_width(20), px(196.));
        assert_eq!(select_width(23), px(218.5));
        assert_eq!(select_width(24), px(220.));
        assert_eq!(select_width(200), px(220.));
    }

    #[test]
    fn the_current_option_falls_back_to_the_first() {
        let options = vec![
            SelectOption::new("system", "System"),
            SelectOption::new("dark", "Dark"),
        ];
        let key = |option: Option<&SelectOption>| option.map(|option| option.key().to_string());
        let dark = SharedString::from("dark");
        let gone = SharedString::from("sepia");
        assert_eq!(
            key(current_option(&options, Some(&dark))),
            Some("dark".into())
        );
        assert_eq!(key(current_option(&options, None)), Some("system".into()));
        assert_eq!(
            key(current_option(&options, Some(&gone))),
            Some("system".into())
        );
        assert_eq!(key(current_option(&[], Some(&dark))), None);
    }
}
