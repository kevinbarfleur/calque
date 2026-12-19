//! Toasts: transient cards that confirm or report something, stacked at the
//! window's top right (PRM-50, PRM-51, MOT-33).
//!
//! # Anatomy
//!
//! A card as wide as the stack, radius 12, on the floating surface (the
//! overlay fill, a hairline edge, the floating shadow: PRM-50's `0 4px
//! 12px`). One row, centred, padded 10 above and below, 13 before and 4
//! after, its parts 12 apart (PRM-50: 11):
//!
//! - the status icon, 18 px, in the kind's strong step, on a 28 px disc of
//!   the kind's tint. The reference tints the whole card; with our hues that
//!   takes the description and the caption under 4.5:1 in the dark scheme,
//!   so the tint sits behind the icon (see [`Tone`]);
//! - the text, 1 px between lines: the title 13 on 17 at weight 600, the
//!   description 13 on 17 in the secondary colour, the caption 12 on 18 in
//!   the tertiary colour on one line ending in an ellipsis;
//! - under the text, the action: a text button 13 on 20 at weight 700 in the
//!   icon's colour, 4 above it and 4 around it vertically, lined up with the
//!   text;
//! - the close button: the round 28 px icon button with a 14 px cross,
//!   named "Close notification".
//!
//! # Kinds
//!
//! | Kind | Icon | Tint and ink |
//! | --- | --- | --- |
//! | [`ToastKind::Success`] | `CircleCheckBig` | the success hue |
//! | [`ToastKind::Error`] | `CircleX` | the danger hue; the description carries the detail |
//! | [`ToastKind::Warning`] | `TriangleAlert` | the waiting hue, such as a strong agent alert |
//! | [`ToastKind::Info`] | `Info` | no disc; the secondary text colour |
//! | [`ToastKind::Plain`] | none | none; the action in the secondary text colour |
//!
//! # States
//!
//! - The card: hovered while the pointer rests on it (which holds the stack);
//!   no pressed or selected state of its own.
//! - The close button: the round icon button's hover wash, pressed wash and
//!   focus ring.
//! - The action: under the pointer its label moves a status step toward the
//!   text colour, timed as every hover; while pressed it dims at once
//!   (MOT-33: an instant opacity swap); a focus ring for keyboard focus.
//! - The body, when the toast has [`Toast::on_press`]: the same dim while
//!   pressed and the focus ring.
//! - Disabled, loading, empty and error states do not apply: a toast is
//!   never disabled, an error is a kind, and an empty stack draws nothing.
//!
//! # Stack
//!
//! A column 360 px wide (PRM-51), 16 px from the window's right edge and 16
//! px below its top, or below a band the owner names such as a title bar
//! ([`ToastStack::below`]), cards 8 px apart. The newest is on top. At most
//! [`LIMIT`] show; an older one waits, not drawn and its dwell held, until a
//! newer one leaves (PRM-51: "the rest are not rendered until a slot frees").
//! Only the cards take the pointer; the gaps between them pass it through.
//!
//! # Timing
//!
//! A toast stays [`DWELL`] (4 s), or the dwell its owner gives, such as
//! [`STRONG_DWELL`] for a strong agent alert (PRM-51); [`Toast::sticky`]
//! stays until dismissed. Every dwell holds while the pointer rests on a
//! card, while the keyboard is in one, and while the window is in the
//! background, and resumes with what was left. Pressing the close button,
//! the action (unless it keeps the toast open) or the body ends it.
//! Raising a toast under the id of one still there updates it in place and
//! starts its dwell again.
//!
//! # Motion
//!
//! A card arrives from 12 px to the right as it fades in over 200 ms
//! ease-out, and leaves with a 160 ms fade in place (12-gaps 4). The cards
//! after it then glide to their new places on the glide spring, as they do
//! when a new card pushes them down. Under reduced motion the cards fade in
//! place and take their new places at once.
//!
//! # Automation
//!
//! - The stack: a region `toasts`, "Notifications".
//! - A card: `toast.<id>`, an alert for an error and a notice otherwise
//!   ([`ToastKind::role`]), named by its title, its kind as its value
//!   (`info`, `success`, `warning`, `error`, `plain`), the description and
//!   the caption as its description, hovered while the pointer rests on it.
//! - Its parts: `toast.<id>.close` (icon button), `toast.<id>.action` and
//!   `toast.<id>.body` (buttons), with hovered, pressed, focused and
//!   focus-visible.
//! - A leaving card has no node, so a script waits for a toast to end by
//!   waiting for its node to go.
//! - [`Toasts`] emits a [`ToastEvent`] for every toast raised, acted on and
//!   ended, with the reason ([`ToastEnd`]); [`Toasts::list`] reads every
//!   toast with its place and what is left of its dwell.
//!
//! # Use
//!
//! Mount one [`ToastStack`] in the main window's root view, and raise toasts
//! from anywhere with [`show`]:
//!
//! ```ignore
//! ui::toast::show(
//!     Toast::error("Could not set the model").description(error.to_string()),
//!     cx,
//! );
//! ```

mod card;
pub(crate) mod countdown;
pub(crate) mod layer;
mod queue;
mod stack;
mod store;

pub use card::{CardFrame, CardMotion, Tone, node_id};
pub use queue::Place;
pub use stack::{STACK_NODE, ToastStack, width};
pub use store::{ToastEnd, ToastEvent, ToastState, Toasts, dismiss, show};

use crate::automation::Role;
use crate::motion::duration;
use gpui_kit::{App, SharedString, Window};
use serde::Serialize;
use std::rc::Rc;
use std::time::Duration;

/// The prefix of every card's automation id.
pub const NODE: &str = "toast";

/// How many toasts show at once (PRM-51).
pub const LIMIT: usize = 4;

/// How long a toast stays: [`duration::TOAST_DWELL`]. A dwell, not motion:
/// it holds under reduced motion.
pub const DWELL: Duration = duration::TOAST_DWELL;

/// How long a strong agent alert stays: [`duration::TOAST_STRONG_DWELL`].
pub const STRONG_DWELL: Duration = duration::TOAST_STRONG_DWELL;

/// What a toast reports, which sets its icon and its tint (PRM-50).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToastKind {
    /// No icon and no tint.
    #[default]
    Plain,
    Info,
    Success,
    Warning,
    /// Something failed; its description says what.
    Error,
}

impl ToastKind {
    pub const ALL: [Self; 5] = [
        Self::Plain,
        Self::Info,
        Self::Success,
        Self::Warning,
        Self::Error,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Info => "info",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }

    /// The card's automation role: a failure is announced at once, an
    /// alert; every other toast is a notice, read when the person reaches it.
    pub fn role(self) -> Role {
        match self {
            Self::Error => Role::Alert,
            Self::Plain | Self::Info | Self::Success | Self::Warning => Role::Notice,
        }
    }
}

pub(crate) type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
type OnDismiss = Rc<dyn Fn(ToastEnd, &mut App)>;

/// A toast's one action (PRM-50).
#[derive(Clone)]
pub struct ToastAction {
    pub(crate) label: SharedString,
    pub(crate) handler: Handler,
    /// Whether pressing it ends the toast (PRM-50: by default).
    pub(crate) dismisses: bool,
}

/// What a toast says and does. See the module documentation.
#[derive(Clone)]
pub struct Toast {
    pub(crate) id: Option<SharedString>,
    pub(crate) kind: ToastKind,
    pub(crate) title: SharedString,
    pub(crate) description: Option<SharedString>,
    pub(crate) caption: Option<SharedString>,
    pub(crate) dwell: Option<Duration>,
    pub(crate) action: Option<ToastAction>,
    pub(crate) on_press: Option<Handler>,
    pub(crate) on_dismiss: Option<OnDismiss>,
}

impl Toast {
    /// A toast with no icon and no tint.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            id: None,
            kind: ToastKind::Plain,
            title: title.into(),
            description: None,
            caption: None,
            dwell: Some(DWELL),
            action: None,
            on_press: None,
            on_dismiss: None,
        }
    }

    pub fn info(title: impl Into<SharedString>) -> Self {
        Self::new(title).kind(ToastKind::Info)
    }

    pub fn success(title: impl Into<SharedString>) -> Self {
        Self::new(title).kind(ToastKind::Success)
    }

    pub fn warning(title: impl Into<SharedString>) -> Self {
        Self::new(title).kind(ToastKind::Warning)
    }

    /// A failure; give its detail with [`Toast::description`].
    pub fn error(title: impl Into<SharedString>) -> Self {
        Self::new(title).kind(ToastKind::Error)
    }

    pub fn kind(mut self, kind: ToastKind) -> Self {
        self.kind = kind;
        self
    }

    /// Its id, from data, such as `copy`. A toast raised under the id of one
    /// still there replaces it in place. By default each toast gets the next
    /// number.
    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// A short line under the text, such as who raised it (PRM-52: "from
    /// <origin>").
    pub fn caption(mut self, caption: impl Into<SharedString>) -> Self {
        self.caption = Some(caption.into());
        self
    }

    /// How long it stays, instead of [`DWELL`]. A zero dwell never ends on
    /// its own.
    pub fn dwell(mut self, dwell: Duration) -> Self {
        self.dwell = Some(dwell);
        self
    }

    /// Stays until the person or the application dismisses it.
    pub fn sticky(mut self) -> Self {
        self.dwell = None;
        self
    }

    /// Its one action: pressing it runs `handler`, then ends the toast.
    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some(ToastAction {
            label: label.into(),
            handler: Rc::new(handler),
            dismisses: true,
        });
        self
    }

    /// Pressing the action keeps the toast (PRM-50: `dismissOnPress`).
    pub fn keep_open_on_action(mut self) -> Self {
        if let Some(action) = &mut self.action {
            action.dismisses = false;
        }
        self
    }

    /// Makes the icon and the text one button: pressing it runs `handler`,
    /// then ends the toast (PRM-50).
    pub fn on_press(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_press = Some(Rc::new(handler));
        self
    }

    /// Called once when the toast ends, with why. Called after the store is
    /// updated, so it may raise another toast.
    pub fn on_dismiss(mut self, on_dismiss: impl Fn(ToastEnd, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(on_dismiss));
        self
    }

    pub fn title(&self) -> &SharedString {
        &self.title
    }

    pub fn toast_kind(&self) -> ToastKind {
        self.kind
    }

    /// What the card's node reads after its name: the description, then the
    /// caption.
    pub(crate) fn details(&self) -> Option<SharedString> {
        match (&self.description, &self.caption) {
            (Some(description), Some(caption)) => Some(format!("{description}\n{caption}").into()),
            (Some(one), None) | (None, Some(one)) => Some(one.clone()),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::px;

    #[test]
    fn the_stack_takes_the_reference_placement() {
        assert_eq!(width(), px(360.));
        assert_eq!(crate::tokens::space::XL, px(16.), "from the top and right");
        assert_eq!(crate::tokens::space::MD, px(8.), "between cards");
        assert_eq!(LIMIT, 4);
        assert_eq!(DWELL, Duration::from_millis(4000));
        assert_eq!(STRONG_DWELL, Duration::from_millis(8000));
    }

    #[test]
    fn a_toast_names_its_kind_and_reads_its_details() {
        let kinds: Vec<&str> = ToastKind::ALL.iter().map(|kind| kind.as_str()).collect();
        assert_eq!(kinds, ["plain", "info", "success", "warning", "error"]);
        let toast = Toast::error("Could not save").description("Disk full");
        assert_eq!(toast.toast_kind(), ToastKind::Error);
        assert_eq!(toast.details().as_deref(), Some("Disk full"));
        let toast = toast.caption("from build");
        assert_eq!(toast.details().as_deref(), Some("Disk full\nfrom build"));
        assert_eq!(Toast::new("Copied").details(), None);
        assert_eq!(Toast::new("Copied").dwell, Some(DWELL));
        assert_eq!(Toast::new("Copied").sticky().dwell, None);
        let kept = Toast::new("Moment marked")
            .action("Open", |_, _| {})
            .keep_open_on_action();
        assert!(!kept.action.unwrap().dismisses);
        assert!(
            Toast::new("Done")
                .action("Open", |_, _| {})
                .action
                .unwrap()
                .dismisses
        );
    }
}
