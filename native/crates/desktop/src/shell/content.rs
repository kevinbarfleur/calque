//! What every section showing the service's content shares: the library it
//! reads, the times it shows, and what it says while the service starts,
//! loads, fails or does not answer.
//!
//! # States
//!
//! A section never shows an empty list that looks normal:
//!
//! - While the service is looked for or started, a list says so in its
//!   status line and the detail shows the loader.
//! - While a piece loads, the same.
//! - While the service does not answer, a list says "Not connected to the
//!   service." in the danger tone, above what it read before, if anything,
//!   and a detail with nothing to show says what failed and what to do,
//!   with Try again (`service.reconnect`). The sidebar header shows the
//!   connection dot (SH-13), its tooltip saying why, as Hideout's does
//!   while its agent server does not answer.
//! - A piece that failed while the service answers says why in the same
//!   places, in the same tone.
//!
//! # Times
//!
//! The service's times are local clock times (`service::time`); they are
//! read in the zone of the design system's calendar and shown in its
//! vocabulary (`ui::time`): a clock time today, a day line otherwise.

#[cfg(test)]
mod tests;

use super::Shell;
use crate::commands::{Command, Invocation, Runs as _};
use crate::library::{Content, Load, Status};
use gpui_kit::*;
use ui::automation::{Node, Role};
use ui::tokens::{dialog, space, text};
use ui::{
    ActiveTheme as _, Automation as _, Button, ButtonVariant, Dot, DotKind, LoadingRegion,
    StatusLine, StatusTone,
};

/// The automation id of the header's connection dot.
pub const DOT: &str = "sidebar.connection";
/// What a list says above what it read before, while the service does not answer.
pub const NOT_CONNECTED: &str = "Not connected to the service.";
/// The title of a detail while the service does not answer.
pub fn unreachable_title() -> String {
    format!(
        "The {} service does not answer",
        crate::branding::display_name()
    )
}

/// What a list or a detail says while the service is looked for or started.
fn starting() -> String {
    format!("Starting the {} service", crate::branding::display_name())
}

/// What a section's content is waiting on.
pub(super) enum Waiting {
    /// The service is looked for or started.
    Starting,
    /// The service does not answer, and why.
    Unreachable(String),
    /// A piece is on its way.
    Loading,
    /// A piece failed while the service answers, and why.
    Failed(String),
}

/// What blocks a piece from showing, if anything: the service's state
/// first, then the piece's own.
pub(super) fn waiting_on<T>(content: &Content, load: &Load<T>) -> Option<Waiting> {
    if load.ready().is_some() {
        return None;
    }
    Some(match (&content.status, load) {
        (Status::Unreachable { reason, .. }, _) => Waiting::Unreachable(reason.clone()),
        (_, Load::Failed(why)) => Waiting::Failed(why.clone()),
        (Status::Starting, _) => Waiting::Starting,
        _ => Waiting::Loading,
    })
}

/// A list's line for what it waits on.
pub(super) fn list_status(id: &str, waiting: &Waiting, loading: &'static str) -> StatusLine {
    match waiting {
        Waiting::Starting => StatusLine::new(id.to_string(), starting()),
        Waiting::Loading => StatusLine::new(id.to_string(), loading),
        Waiting::Unreachable(_) => {
            StatusLine::new(id.to_string(), NOT_CONNECTED).tone(StatusTone::Danger)
        }
        Waiting::Failed(why) => {
            StatusLine::new(id.to_string(), why.clone()).tone(StatusTone::Danger)
        }
    }
}

/// The line a list shows above what it read before while the service does
/// not answer.
pub(super) fn stale_line(id: &str, content: &Content) -> Option<StatusLine> {
    matches!(content.status, Status::Unreachable { .. })
        .then(|| StatusLine::new(id.to_string(), NOT_CONNECTED).tone(StatusTone::Danger))
}

impl Shell {
    /// A detail's panel for what it waits on: the loader, or what failed
    /// and what to do.
    pub(super) fn detail_waiting(
        &self,
        scope: &str,
        waiting: &Waiting,
        loading: &'static str,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (title, detail, advice) = match waiting {
            Waiting::Starting | Waiting::Loading => {
                let label = match waiting {
                    Waiting::Starting => starting(),
                    _ => loading.to_string(),
                };
                return div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        LoadingRegion::new(format!("{scope}.loading"), label, true)
                            .centered()
                            .slow_detail("The service may be busy."),
                    )
                    .into_any_element();
            }
            Waiting::Unreachable(reason) => (unreachable_title(), reason.clone(), content.advice()),
            Waiting::Failed(why) => (
                "This could not be read".to_string(),
                why.clone(),
                "The service answered with an error: try again, or look at its log.",
            ),
        };
        let colors = cx.theme().colors;
        let line = |id: String, role: Role, value: String, size: (Pixels, Pixels)| {
            div()
                .w_full()
                .text_center()
                .text_size(size.0)
                .line_height(size.1)
                .child(value.clone())
                .automation(Node::new(id, role, value))
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .px(space::XXL)
            .child(
                div()
                    .w_full()
                    .max_w(dialog::WIDTH)
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(space::MD)
                    .child(
                        line(
                            format!("{scope}.service.title"),
                            Role::Heading,
                            title.clone(),
                            text::TITLE,
                        )
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text),
                    )
                    .child(
                        line(
                            format!("{scope}.service.reason"),
                            Role::Status,
                            detail,
                            text::BODY,
                        )
                        .text_color(colors.danger),
                    )
                    .child(
                        line(
                            format!("{scope}.service.advice"),
                            Role::Text,
                            advice.to_string(),
                            text::BODY,
                        )
                        .text_color(colors.text_secondary),
                    )
                    .child(
                        div().pt(space::SM).child(
                            Button::new(format!("{scope}.service.retry"), "Try again")
                                .variant(ButtonVariant::Secondary)
                                .runs(Command::ServiceReconnect, cx)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let _ = this.run(
                                        Invocation::new(Command::ServiceReconnect),
                                        window,
                                        cx,
                                    );
                                })),
                        ),
                    )
                    .automation(Node::new(format!("{scope}.service"), Role::Region, title)),
            )
            .into_any_element()
    }

    /// The dot beside the brand while the service does not answer, named
    /// "Disconnected", its tooltip saying why (SH-13). Looking for the
    /// service is not a disconnection.
    pub(super) fn connection_dot(&self, cx: &App) -> Option<AnyElement> {
        let library = crate::library::global(cx)?;
        let reason = library.read(cx).sentence()?;
        Some(
            div()
                .id(DOT)
                .p(space::SM)
                .child(Dot::new(DotKind::Error))
                .tooltip(ui::tooltip(format!("Disconnected: {reason}")))
                .automation(Node::new(DOT, Role::Status, "Disconnected").description(reason))
                .into_any_element(),
        )
    }

    /// Looks for the service again: Try again.
    pub(super) fn reconnect_service(&mut self, cx: &mut Context<Self>) {
        if let Some(library) = crate::library::global(cx) {
            library.update(cx, |library, cx| library.reconnect(cx));
        }
    }
}

/// A service time, as the design system shows a moment: the clock time
/// today, the day line on another day.
pub(super) fn moment<V: 'static>(local: Option<&str>, cx: &mut Context<V>) -> Option<SharedString> {
    let zone = ui::time::calendar(cx).zone;
    let at = service::time::local(local?, &zone)?;
    ui::time::moment(Some(at), cx)
}

/// A service time's clock time alone, "07:01" or "7:01 AM" as the system
/// writes it.
pub(super) fn clock(local: Option<&str>, cx: &mut App) -> Option<SharedString> {
    let zone = ui::time::calendar(cx).zone;
    let at = service::time::local(local?, &zone)?;
    ui::time::clock_time(Some(at), cx)
}

/// A service time's day, as a heading over that day's rows: "Today",
/// "Yesterday", "Dec 16".
pub(super) fn day<V: 'static>(local: Option<&str>, cx: &mut Context<V>) -> Option<SharedString> {
    let zone = ui::time::calendar(cx).zone;
    let at = service::time::local(local?, &zone)?;
    ui::time::day_heading(Some(at), cx)
}

/// A run's time, as [`moment`]: when it ended, else when it started.
pub(super) fn run_moment<V: 'static>(
    run: &str,
    ended: Option<&str>,
    cx: &mut Context<V>,
) -> Option<SharedString> {
    let zone = ui::time::calendar(cx).zone;
    let at = service::time::run_time(run, ended, &zone)?;
    ui::time::moment(Some(at), cx)
}

/// `count` of a thing, its name made plural past one: "1 run", "13 runs".
pub(super) fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}
