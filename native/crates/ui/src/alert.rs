//! Alerts and prompts: a blocking question or message raised from anywhere,
//! queued, and shown one at a time in a dialog (PRM-40).
//!
//! # Anatomy
//!
//! An alert dialog ([`Dialog::alert`]): 400 px wide, the alert's title as
//! the title and its message as the subtitle, no close button. Its buttons
//! are placed by role ([`arrange`]):
//!
//! - Up to two actions: the preferred action (the one marked preferred, else
//!   the first) is the footer's primary, the other action sits on its leading
//!   edge, and the cancel button is the secondary.
//! - Three actions or more: the body lists them as full-width buttons, 7 px
//!   apart, in their order; the footer holds only the cancel button.
//! - A destructive button takes the destructive look; listed buttons are
//!   otherwise plain.
//! - A button without a label reads "OK"; an alert without buttons has one
//!   "OK", and a prompt without buttons has "Cancel" and "OK".
//!
//! A prompt ([`Alert::prompt`]) adds a field to the body (the design
//! system's [`TextField`], `<id>.field`), masked for a secret.
//!
//! # Answers
//!
//! Any button closes the alert, then calls its handler with the [`Reply`]: the
//! button's key and, for a prompt, the field's text. A prompt can check its
//! text ([`Prompt::validate`]): an action pressed with a text it refuses
//! keeps the alert open, shows the reason under the field and shakes the
//! card (under reduced motion, its edge flashes). The cancel button is never
//! checked. The reason leaves as soon as the text changes.
//!
//! # Keys and dismissal
//!
//! Enter in a prompt's field presses the preferred action. Escape and a
//! press on the scrim press the cancel button; without one, a cancelable
//! alert (the default) closes and runs its dismiss handler, and one that is
//! not cancelable refuses: it shakes and stays ([`arrange::dismissal`]).
//!
//! # Queue
//!
//! First in, first out: only the head shows, and answering it shows the next
//! at once in the same dialog, its keyboard on the new alert's first stop.
//! The last one leaves with the dialog's motion, keeping its content.
//!
//! # Automation
//!
//! The host's dialog is `<id>` (role alert dialog, modal, named by the
//! alert's title);
//! every button is `<id>.action.<key>`, in the footer or listed; the field is
//! `<id>.field`.
//!
//! # Use
//!
//! A window keeps one [`Alerts`] entity and draws one [`AlertHost`] for it;
//! anything that can reach the entity raises an alert with [`Alerts::show`].

mod arrange;
#[cfg(test)]
mod tests;

pub use arrange::{AlertRole, Arrangement, Dismiss, Layout, arrange, dismissal};

use crate::button::{Button, ButtonVariant};
use crate::dialog::{BODY_GAP, Dialog, DialogAction, LIST_GAP, Place};
use crate::refusal::Refusal;
use crate::text_field::TextField;
use crate::tokens::ControlSize;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, RenderOnce,
    SharedString, Styled as _, Subscription, Window, div,
};
use std::collections::VecDeque;
use std::rc::Rc;

/// Names an alert for as long as the application runs.
pub type AlertId = u64;

/// What the person answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub alert: AlertId,
    /// The key of the button pressed.
    pub button: SharedString,
    /// A prompt's text.
    pub text: Option<SharedString>,
}

type ReplyHandler = Rc<dyn Fn(&Reply, &mut Window, &mut App)>;
type DismissHandler = Rc<dyn Fn(&mut Window, &mut App)>;
type Validate = Rc<dyn Fn(&str) -> Result<(), SharedString>>;

/// The label of a button that has none (PRM-40).
const OK: &str = "OK";
const CANCEL: &str = "Cancel";

/// One button of an alert.
#[derive(Clone)]
pub struct AlertButton {
    key: SharedString,
    label: SharedString,
    role: AlertRole,
    preferred: bool,
    command: Option<SharedString>,
    handler: Option<ReplyHandler>,
}

impl AlertButton {
    /// An action. `key` names it among the alert's buttons, so it is
    /// `<host>.action.<key>`; an empty `label` reads "OK".
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            role: AlertRole::Default,
            preferred: false,
            command: None,
            handler: None,
        }
    }

    /// The button that answers "no": Escape and a press on the scrim press it.
    pub fn cancel(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            role: AlertRole::Cancel,
            ..Self::new(key, label)
        }
    }

    /// An action that deletes or ends something.
    pub fn destructive(mut self) -> Self {
        self.role = AlertRole::Destructive;
        self
    }

    /// The action Enter presses in a prompt, and the footer's primary.
    pub fn preferred(mut self) -> Self {
        self.preferred = true;
        self
    }

    /// The id of the command the button runs, from the command table.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    /// Called once the alert has closed.
    pub fn on_press(mut self, handler: impl Fn(&Reply, &mut Window, &mut App) + 'static) -> Self {
        self.handler = Some(Rc::new(handler));
        self
    }

    pub fn key(&self) -> &SharedString {
        &self.key
    }

    pub fn role(&self) -> AlertRole {
        self.role
    }

    /// The label drawn: "OK" when it has none.
    pub fn label(&self) -> SharedString {
        if self.label.is_empty() {
            OK.into()
        } else {
            self.label.clone()
        }
    }
}

/// The field of a prompt.
#[derive(Clone, Default)]
pub struct Prompt {
    initial: SharedString,
    placeholder: Option<SharedString>,
    secure: bool,
    validate: Option<Validate>,
}

impl Prompt {
    /// A field holding `initial`, such as the name being changed.
    pub fn new(initial: impl Into<SharedString>) -> Self {
        Self {
            initial: initial.into(),
            ..Self::default()
        }
    }

    /// The text shown while the field is empty, which also names it.
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// A secret: the field shows dots, and so does the automation tree.
    pub fn secure(mut self) -> Self {
        self.secure = true;
        self
    }

    /// Checks the text when an action is pressed; an error keeps the alert
    /// open, shows the reason and shakes the card.
    pub fn validate(
        mut self,
        validate: impl Fn(&str) -> Result<(), SharedString> + 'static,
    ) -> Self {
        self.validate = Some(Rc::new(validate));
        self
    }

    /// Why `text` is refused, if it is.
    pub fn check(&self, text: &str) -> Result<(), SharedString> {
        match &self.validate {
            Some(validate) => validate(text),
            None => Ok(()),
        }
    }
}

/// A blocking question or message.
#[derive(Clone)]
pub struct Alert {
    title: SharedString,
    message: Option<SharedString>,
    buttons: Vec<AlertButton>,
    cancelable: bool,
    on_dismiss: Option<DismissHandler>,
    prompt: Option<Prompt>,
}

impl Alert {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            message: None,
            buttons: Vec::new(),
            cancelable: true,
            on_dismiss: None,
            prompt: None,
        }
    }

    /// An alert with a field.
    pub fn prompt(title: impl Into<SharedString>, prompt: Prompt) -> Self {
        Self {
            prompt: Some(prompt),
            ..Self::new(title)
        }
    }

    /// The text under the title.
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn button(mut self, button: AlertButton) -> Self {
        self.buttons.push(button);
        self
    }

    /// Whether Escape and a press on the scrim close an alert that has no
    /// cancel button. True by default; one that must be answered shakes
    /// instead.
    pub fn cancelable(mut self, cancelable: bool) -> Self {
        self.cancelable = cancelable;
        self
    }

    /// Called when the alert is dismissed without a button.
    pub fn on_dismiss(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    pub fn title(&self) -> &SharedString {
        &self.title
    }

    /// The buttons drawn: the alert's own, or the defaults (PRM-40).
    pub fn buttons(&self) -> Vec<AlertButton> {
        if !self.buttons.is_empty() {
            return self.buttons.clone();
        }
        let ok = AlertButton::new("ok", OK);
        if self.prompt.is_some() {
            vec![AlertButton::cancel("cancel", CANCEL), ok]
        } else {
            vec![ok]
        }
    }

    /// Where the buttons go.
    pub fn arrangement(&self) -> Arrangement {
        let roles: Vec<(AlertRole, bool)> = self
            .buttons()
            .iter()
            .map(|button| (button.role, button.preferred))
            .collect();
        arrange(&roles)
    }
}

/// Alerts in the order they were raised.
#[derive(Default)]
pub struct Queue {
    alerts: VecDeque<(AlertId, Alert)>,
    next: AlertId,
}

impl Queue {
    pub fn push(&mut self, alert: Alert) -> AlertId {
        self.next += 1;
        self.alerts.push_back((self.next, alert));
        self.next
    }

    /// The alert that shows.
    pub fn head(&self) -> Option<(AlertId, &Alert)> {
        self.alerts.front().map(|(id, alert)| (*id, alert))
    }

    /// Takes an alert out, wherever it waits.
    pub fn remove(&mut self, id: AlertId) -> Option<Alert> {
        let index = self.alerts.iter().position(|(each, _)| *each == id)?;
        self.alerts.remove(index).map(|(_, alert)| alert)
    }

    pub fn len(&self) -> usize {
        self.alerts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.alerts.is_empty()
    }
}

/// The alerts of a window.
#[derive(Default)]
pub struct Alerts {
    queue: Queue,
    /// The head prompt's text.
    field: Option<(AlertId, Entity<InputState>)>,
    error: Option<SharedString>,
    refusal: Refusal,
    _edits: Option<Subscription>,
}

impl Alerts {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues `alert`; it shows once those before it are answered.
    pub fn show(&mut self, alert: Alert, cx: &mut Context<Self>) -> AlertId {
        let id = self.queue.push(alert);
        cx.notify();
        id
    }

    /// Takes an alert out without an answer, such as a question that no
    /// longer stands.
    pub fn withdraw(&mut self, id: AlertId, cx: &mut Context<Self>) -> bool {
        let removed = self.queue.remove(id).is_some();
        if removed {
            self.forget(id);
            cx.notify();
        }
        removed
    }

    /// The alert that shows.
    pub fn head(&self) -> Option<AlertId> {
        self.queue.head().map(|(id, _)| id)
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// The reason the head prompt's text was refused, until it changes.
    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    /// Drops the field and the refusal reason of an alert that is gone.
    fn forget(&mut self, id: AlertId) {
        if self.field.as_ref().is_some_and(|(owner, _)| *owner == id) {
            self.field = None;
            self._edits = None;
            self.error = None;
        }
    }

    /// The field of the prompt `id`, made the first time it shows.
    fn field(
        &mut self,
        id: AlertId,
        prompt: &Prompt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some((_, state)) = self.field.as_ref().filter(|(owner, _)| *owner == id) {
            return state.clone();
        }
        let (initial, secure) = (prompt.initial.clone(), prompt.secure);
        let state = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(secure)
                .default_value(initial)
        });
        // A refusal's reason leaves on the next edit.
        self._edits = Some(cx.subscribe(&state, |alerts, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) && alerts.error.take().is_some() {
                cx.notify();
            }
        }));
        self.error = None;
        self.field = Some((id, state.clone()));
        state
    }

    /// Answers the alert `id` with its button `index`: the alert closes and
    /// the button's handler and reply come back, or the prompt's text is
    /// refused and the alert stays.
    fn answer(
        &mut self,
        id: AlertId,
        index: usize,
        cx: &mut Context<Self>,
    ) -> Option<(Option<ReplyHandler>, Reply)> {
        let (_, alert) = self.queue.head().filter(|(head, _)| *head == id)?;
        let button = alert.buttons().get(index)?.clone();
        let text = self
            .field
            .as_ref()
            .filter(|(owner, _)| *owner == id)
            .map(|(_, state)| state.read(cx).value());
        if let (Some(prompt), Some(text)) = (&alert.prompt, &text)
            && button.role != AlertRole::Cancel
            && let Err(reason) = prompt.check(text)
        {
            self.error = Some(reason);
            self.refusal.raise();
            cx.notify();
            return None;
        }
        self.queue.remove(id);
        self.forget(id);
        cx.notify();
        Some((
            button.handler,
            Reply {
                alert: id,
                button: button.key,
                text,
            },
        ))
    }

    /// Dismisses the alert `id`: presses its cancel button, or closes it and
    /// returns its dismiss handler.
    fn dismiss(&mut self, id: AlertId, cx: &mut Context<Self>) -> Dismissed {
        let Some((_, alert)) = self.queue.head().filter(|(head, _)| *head == id) else {
            return Dismissed::Nothing;
        };
        match dismissal(&alert.arrangement(), alert.cancelable) {
            Dismiss::Press(index) => Dismissed::Press(index),
            Dismiss::Close => {
                let handler = alert.on_dismiss.clone();
                self.queue.remove(id);
                self.forget(id);
                cx.notify();
                Dismissed::Closed(handler)
            }
            Dismiss::Refuse => Dismissed::Nothing,
        }
    }
}

/// What a dismissal led to.
enum Dismissed {
    Press(usize),
    Closed(Option<DismissHandler>),
    Nothing,
}

/// Presses the button `index` of the alert `id`; its handler runs once the
/// alert has closed, outside the entity's update.
fn press(alerts: &Entity<Alerts>, id: AlertId, index: usize, window: &mut Window, cx: &mut App) {
    let answered = alerts.update(cx, |alerts, cx| alerts.answer(id, index, cx));
    if let Some((Some(handler), reply)) = answered {
        handler(&reply, window, cx);
    }
}

fn dismiss(alerts: &Entity<Alerts>, id: AlertId, window: &mut Window, cx: &mut App) {
    match alerts.update(cx, |alerts, cx| alerts.dismiss(id, cx)) {
        Dismissed::Press(index) => press(alerts, id, index, window, cx),
        Dismissed::Closed(Some(handler)) => handler(window, cx),
        Dismissed::Closed(None) | Dismissed::Nothing => {}
    }
}

/// Draws the head of a window's alerts in a dialog.
#[derive(IntoElement)]
pub struct AlertHost {
    id: SharedString,
    alerts: Entity<Alerts>,
}

impl AlertHost {
    /// `id` is the dialog's automation id.
    pub fn new(id: impl Into<SharedString>, alerts: &Entity<Alerts>) -> Self {
        Self {
            id: id.into(),
            alerts: alerts.clone(),
        }
    }
}

/// A button for the alert's button `index`, in the footer.
fn footer_action(
    alerts: &Entity<Alerts>,
    id: AlertId,
    buttons: &[AlertButton],
    index: usize,
) -> DialogAction {
    let button = &buttons[index];
    let alerts = alerts.clone();
    let mut action = DialogAction::new(button.key.clone(), button.label())
        .on_press(move |window, cx| press(&alerts, id, index, window, cx));
    if button.role == AlertRole::Destructive {
        action = action.destructive();
    }
    if let Some(command) = &button.command {
        action = action.command(command.clone());
    }
    action
}

impl RenderOnce for AlertHost {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let head = self
            .alerts
            .read(cx)
            .queue
            .head()
            .map(|(id, alert)| (id, alert.clone()));
        let Some((alert_id, alert)) = head else {
            // Closed: the dialog leaves with what it showed.
            return Dialog::new(self.id, "").alert();
        };
        let buttons = alert.buttons();
        let arrangement = alert.arrangement();
        let field = alert.prompt.as_ref().map(|prompt| {
            let state = self
                .alerts
                .update(cx, |alerts, cx| alerts.field(alert_id, prompt, window, cx));
            (prompt.clone(), state)
        });
        let (error, refusal) = {
            let alerts = self.alerts.read(cx);
            (alerts.error.clone(), alerts.refusal)
        };

        let alerts = self.alerts.clone();
        let mut dialog = Dialog::new(self.id.clone(), alert.title.clone())
            .alert()
            .open(true)
            .key(alert_id.to_string())
            .dismissable(dismissal(&arrangement, alert.cancelable) != Dismiss::Refuse)
            .refusal(refusal)
            .on_close(move |_, window, cx| dismiss(&alerts, alert_id, window, cx));
        if let Some(message) = &alert.message {
            dialog = dialog.subtitle(message.clone());
        }

        let (footer, rows) = match &arrangement.layout {
            Layout::Footer {
                leading,
                secondary,
                primary,
            } => ([*leading, *secondary, *primary], Vec::new()),
            Layout::Listed { rows, secondary } => ([None, *secondary, None], rows.clone()),
        };
        for (place, index) in Place::ORDER.into_iter().zip(footer) {
            if let Some(index) = index {
                let action = footer_action(&self.alerts, alert_id, &buttons, index);
                dialog = match place {
                    Place::Leading => dialog.leading(action),
                    Place::Secondary => dialog.secondary(action),
                    Place::Primary => dialog.primary(action),
                };
            }
        }

        if field.is_none() && rows.is_empty() {
            return dialog;
        }
        let host = self.id.clone();
        let alerts = self.alerts.clone();
        let preferred = arrangement.preferred;
        let label = alert.title.clone();
        dialog.body(move |_, _| {
            let field = field.as_ref().map(|(prompt, state)| {
                let alerts = alerts.clone();
                let mut text = TextField::new(format!("{host}.field"), label.clone(), state)
                    .error(error.clone())
                    .on_submit(move |_, window, cx| {
                        if let Some(index) = preferred {
                            press(&alerts, alert_id, index, window, cx);
                        }
                    });
                if let Some(placeholder) = &prompt.placeholder {
                    text = text.placeholder(placeholder.clone());
                }
                text
            });
            let list = (!rows.is_empty()).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap(LIST_GAP)
                    .children(rows.iter().map(|&index| {
                        let button = &buttons[index];
                        let alerts = alerts.clone();
                        let variant = if button.role == AlertRole::Destructive {
                            ButtonVariant::Destructive
                        } else {
                            ButtonVariant::Secondary
                        };
                        let mut row =
                            Button::new(format!("{host}.action.{}", button.key), button.label())
                                .variant(variant)
                                .size(ControlSize::Large)
                                .on_click(move |_, window, cx| {
                                    press(&alerts, alert_id, index, window, cx)
                                });
                        if let Some(command) = &button.command {
                            row = row.command(command.clone());
                        }
                        row
                    }))
            });
            div()
                .flex()
                .flex_col()
                .gap(BODY_GAP)
                .children(field)
                .children(list)
                .into_any_element()
        })
    }
}
