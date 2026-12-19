//! The component gallery in the window: the design system's sections, for
//! review in both schemes, opened with `gallery.open`.
//!
//! The gallery covers the whole window below its own title bar, instead of
//! opening a window of its own: the control surface, its captures and its
//! input reach the window as they reach its sections, the window's one toast
//! stack and pill host draw the gallery's toasts and pill (the stores behind
//! them belong to the application, so a second window would draw each toast
//! twice), and the scheme, which belongs to the application too, switches
//! the gallery and the window together. While it shows, every other command
//! waits (see `Command::in_gallery`).
//!
//! The title bar holds the title, which drags the window, the close button
//! `gallery.close`, and the window's own buttons. The gallery itself is
//! `ui::gallery::Gallery`; its rows change section through
//! `gallery.section`, and its scheme switch applies the scheme as
//! `window.scheme` does.

use super::Shell;
use super::title_bar::{self, Drags as _, InTitleBar as _, PaneHeader};
use crate::commands::{Command, Invocation, Runs as _};
use gpui_kit::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, Window, div,
};
use ui::automation::{Automation as _, Node, Role};
use ui::gallery::{Gallery, Section};
use ui::tokens::space;
use ui::{Anchor, Button, ButtonVariant, ControlSize};

/// The gallery's title, in its title bar.
const TITLE: &str = "Component gallery";

impl Shell {
    /// The section the gallery shows, while it covers the window.
    pub(super) fn gallery_section(&self, cx: &App) -> Option<Section> {
        self.gallery
            .as_ref()
            .filter(|_| self.gallery_open)
            .map(|gallery| gallery.read(cx).section())
    }

    /// Shows the gallery, made on first use and kept, so it opens again on
    /// the section it showed with every section's state.
    pub(super) fn open_gallery(&mut self, cx: &mut Context<Self>) {
        if self.gallery.is_none() {
            let dispatch = self.dispatch.clone();
            let choose = self.dispatch.clone();
            let gallery = Gallery::new(cx);
            gallery.update(cx, |gallery, _| {
                gallery.navigate_with(Command::GallerySection.id(), move |section, window, cx| {
                    dispatch(
                        Invocation::new(Command::GallerySection).text("section", section.key()),
                        window,
                        cx,
                    )
                });
                // The person's choice of that scheme, as `window.scheme` makes it.
                gallery.scheme_with(move |scheme, window, cx| {
                    let preference = crate::appearance::Preference::of(scheme);
                    choose(
                        Invocation::new(Command::AppearanceSet)
                            .text("appearance", preference.key()),
                        window,
                        cx,
                    )
                });
            });
            self.gallery = Some(gallery);
        }
        self.gallery_open = true;
        cx.notify();
    }

    pub(super) fn close_gallery(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.gallery_open = false;
        // The keyboard was in the gallery: the window's chords need it back.
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn show_gallery_section(&mut self, section: Section, cx: &mut Context<Self>) {
        if let Some(gallery) = &self.gallery {
            gallery.update(cx, |gallery, cx| gallery.select(section, cx));
        }
    }

    /// What the window's pill stands over: the gallery's stand-in composer
    /// while it shows. Hideout's stands over the focused pane's composer
    /// otherwise; the shell has none.
    pub(super) fn pill_anchor(&self, cx: &App) -> Option<Anchor> {
        if let Some(gallery) = self.gallery.as_ref().filter(|_| self.gallery_open) {
            return gallery.read(cx).composer(cx);
        }
        None
    }

    /// The gallery under its title bar, filling the window.
    pub(super) fn gallery_view(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let gallery = self.gallery.clone().filter(|_| self.gallery_open)?;
        let content = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .drags()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(TITLE),
            )
            .child(title_bar::drag(space::MD))
            .child(
                Button::new("gallery.close", "Close gallery")
                    .variant(ButtonVariant::Ghost)
                    .size(ControlSize::Small)
                    .runs(Command::GalleryClose, cx)
                    .on_click(cx.listener(|this, _, window, cx| {
                        let _ = this.run(Invocation::new(Command::GalleryClose), window, cx);
                    }))
                    .in_title_bar(),
            )
            .child(title_bar::drag(space::MD))
            .automation(Node::new("gallery.bar", Role::Region, TITLE));
        Some(
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(PaneHeader::new(content, true))
                .child(div().flex_1().min_h_0().child(gallery))
                .into_any_element(),
        )
    }
}

/// View tests: the gallery in the window, and the window's toast stack,
/// pill host and alert host, which the gallery's sections exercise.
#[cfg(test)]
mod tests {
    use crate::commands::Refusal;
    use crate::testing::{facts, mount_shell, run};
    use gpui_kit::TestAppContext;
    use serde_json::json;
    use std::time::Duration;
    use ui::Toast;
    use ui::alert::{Alert, AlertButton};
    use ui::automation::Role;
    use ui::gallery::Section;

    /// Past every entry and dialog motion.
    const SETTLE: Duration = Duration::from_millis(400);

    #[gpui_kit::test]
    fn the_gallery_covers_the_window_then_gives_it_back(cx: &mut TestAppContext) {
        let mut ui = mount_shell(cx);
        ui.frame();
        run(&mut ui, "gallery.open", json!({})).unwrap();
        let tree = ui.frame();
        tree.assert_no_conflicts();
        assert_eq!(tree.unlabeled().count(), 0);
        for id in ["gallery", "gallery.page", "gallery.close", "titlebar.close"] {
            assert!(tree.contains(id), "no `{id}`");
        }
        assert!(!tree.contains("sidebar") && !tree.contains("overview"));
        assert_eq!(
            tree.expect("gallery.close").command.as_deref(),
            Some("gallery.close")
        );
        // Its rows go through the window's command.
        assert_eq!(
            tree.expect("gallery.nav.buttons").command.as_deref(),
            Some("gallery.section")
        );
        ui.click("gallery.nav.buttons");
        assert_eq!(facts(&mut ui).gallery, Some(Section::Buttons));
        assert!(ui.frame().contains("gallery.buttons"));
        assert_eq!(
            ui.read(|shell, cx| shell.control_state(cx))["gallery"],
            json!({ "section": "buttons" })
        );
        // The rest of the window waits.
        assert_eq!(
            run(&mut ui, "tree.open", json!({ "item": "styles" })),
            Err(Refusal::Disabled(
                "The component gallery covers the window: close it first."
            ))
        );
        // The scheme belongs to the whole application: it changes here too.
        run(&mut ui, "appearance.set", json!({ "appearance": "light" })).unwrap();

        ui.click("gallery.close");
        let tree = ui.frame();
        assert!(tree.contains("sidebar") && tree.contains("overview"));
        assert!(!tree.contains("gallery"));
        assert_eq!(facts(&mut ui).gallery, None);
        // It opens again on the section it showed.
        run(&mut ui, "gallery.open", json!({})).unwrap();
        assert_eq!(facts(&mut ui).gallery, Some(Section::Buttons));
    }

    #[gpui_kit::test]
    fn toasts_show_under_the_title_bar(cx: &mut TestAppContext) {
        let mut ui = mount_shell(cx);
        ui.update(|_, _, cx| ui::toast::show(Toast::success("Copied").id("copy"), cx));
        ui.advance(SETTLE);
        let tree = ui.frame();
        let toast = tree.expect("toast.copy");
        assert_eq!(toast.value.as_deref(), Some("success"));
        // 16 px under the title bar, 16 px from the right edge, 360 wide.
        assert_eq!(toast.bounds.y, ui::metrics::TITLE_BAR.as_f32() + 16.);
        assert_eq!(toast.bounds.width, 360.);
        assert_eq!(toast.bounds.x + toast.bounds.width, 1320. - 16.);
        tree.assert_no_conflicts();
    }

    #[gpui_kit::test]
    fn the_gallery_toasts_and_pill_use_the_window_hosts(cx: &mut TestAppContext) {
        let mut ui = mount_shell(cx);
        run(&mut ui, "gallery.open", json!({})).unwrap();
        run(&mut ui, "gallery.section", json!({ "section": "toast" })).unwrap();
        ui.click("gallery.toast.success");
        ui.click("gallery.toast.delete");
        ui.advance(SETTLE);
        let tree = ui.frame();
        tree.assert_no_conflicts();
        // One stack, under the gallery's title bar.
        let stacks = tree
            .nodes
            .iter()
            .filter(|node| &*node.id == "toasts")
            .count();
        assert_eq!(stacks, 1);
        assert!(tree.expect("toasts").bounds.y >= 34.);
        // The pill stands over the section's stand-in composer.
        let (pill, composer) = (
            tree.expect("undo-pill"),
            tree.expect("gallery.toast.composer"),
        );
        assert_eq!(pill.role, Role::Alert);
        assert_eq!(pill.bounds.y + pill.bounds.height, composer.bounds.y - 10.);
        ui.click("undo-pill.undo");
        assert_eq!(
            ui.find("gallery.toast.item").label.as_ref(),
            "The item is here"
        );
    }

    #[gpui_kit::test]
    fn an_alert_raised_on_the_window_shows_and_answers(cx: &mut TestAppContext) {
        let mut ui = mount_shell(cx);
        let answered = std::rc::Rc::new(std::cell::Cell::new(false));
        ui.update(|shell, _, cx| {
            let answered = answered.clone();
            shell.alerts.update(cx, |alerts, cx| {
                alerts.show(
                    Alert::new("Remove the place?")
                        .button(AlertButton::cancel("cancel", "Cancel"))
                        .button(
                            AlertButton::new("remove", "Remove")
                                .destructive()
                                .on_press(move |_, _, _| answered.set(true)),
                        ),
                    cx,
                );
            })
        });
        ui.advance(SETTLE);
        let tree = ui.frame();
        let alert = tree.expect("alert");
        assert_eq!(alert.role, Role::AlertDialog);
        assert!(alert.states.modal);
        assert_eq!(alert.label.as_ref(), "Remove the place?");
        ui.click("alert.action.remove");
        ui.advance(SETTLE);
        assert!(answered.get());
        assert!(!ui.frame().contains("alert"));
    }
}
