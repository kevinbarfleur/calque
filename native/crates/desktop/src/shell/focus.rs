//! Where the keyboard goes when the control that has it leaves the window.
//!
//! A sidebar that collapses under the control holding the keyboard, a
//! gallery that closes over it: the element that had the keyboard is no
//! longer drawn. In Hideout, closing a pane or the split and switching a
//! pane's tab do the same. The toolkit then keeps the focus on nothing the
//! window draws, or drops it with the element, and keys reach no field and
//! no chord: the window's chords are handled by the shell's root, which a
//! key reaches only from an element inside it (task-301, found by F-039).
//!
//! The shell watches for that from its first frame. The frame that no
//! longer draws the focused element gives the keyboard to the shell's root,
//! which answers every window chord (Hideout's gives it to the focused
//! pane's message box first). No path that removes a control needs to do
//! anything of its own, so a new one cannot forget to.
//!
//! A control given the keyboard before it is first drawn is left alone: the
//! toolkit gives it the keyboard once it shows, as Hideout's launch does
//! with the message box of a chat it reopens behind a placeholder. The watch tells
//! the two apart by what had the keyboard when the shell last rendered, and
//! whether the frame before drew it.

use super::Shell;
use gpui_kit::{App, Context, Subscription, WeakFocusHandle, Window};

/// The shell's watch over the keyboard.
pub(super) struct Keyboard {
    _lost: Subscription,
    /// What had the keyboard when the shell last rendered.
    seen: Option<WeakFocusHandle>,
    /// Whether the frame before that render drew it.
    seen_drawn: bool,
}

impl Shell {
    /// Starts the watch, from `Shell::new`: a listener starts once the event
    /// that adds it is handled, so it is in place long before anything that
    /// takes the keyboard can leave.
    pub(super) fn watch_focus(window: &mut Window, cx: &mut Context<Self>) -> Keyboard {
        Keyboard {
            _lost: cx.on_focus_lost(window, |this, window, cx| {
                this.keep_the_keyboard(window, cx)
            }),
            seen: None,
            seen_drawn: false,
        }
    }

    /// Notes what has the keyboard as a frame starts, and whether the frame
    /// before drew it. Called at the start of every render of the shell.
    pub(super) fn note_the_keyboard(&mut self, window: &Window, cx: &App) {
        self.keyboard.seen = window.focused(cx).map(|focused| focused.downgrade());
        self.keyboard.seen_drawn = self.focus.contains_focused(window, cx);
    }

    /// Gives the keyboard a place in the window when nothing it draws has it.
    fn keep_the_keyboard(&self, window: &mut Window, cx: &mut App) {
        if self.focus.contains_focused(window, cx) {
            return;
        }
        if let Some(focused) = window.focused(cx) {
            let left = self.keyboard.seen_drawn
                && self
                    .keyboard
                    .seen
                    .as_ref()
                    .is_some_and(|seen| *seen == focused);
            // Given the keyboard before it was ever drawn: it takes it once it shows.
            if !left {
                return;
            }
        }
        window.focus(&self.focus, cx);
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::Command;
    use crate::shell::Shell;
    use crate::testing::{mount_shell, press, run};
    use gpui_kit::TestAppContext;
    use serde_json::json;
    use ui::testkit::Harness;

    /// The settings gear holds the keyboard.
    fn the_gear_with_the_keyboard(cx: &mut TestAppContext) -> Harness<Shell> {
        let mut ui = mount_shell(cx);
        ui.frame();
        ui.update(|_, window, cx| {
            let gear = ui::automation::focus_handle(window, "sidebar.settings").unwrap();
            window.focus(&gear, cx);
        });
        assert!(ui.find("sidebar.settings").states.focused);
        ui
    }

    /// The window's chords still arrive: with a study open, Ctrl+2 shows
    /// Live and Ctrl+1 the Board again.
    #[track_caller]
    fn chords_work(ui: &mut Harness<Shell>) {
        let study = format!("study:{}", crate::library::fixture::SCENE);
        run(ui, "tree.open", json!({ "item": study })).unwrap();
        press(ui, Command::ViewportLive);
        assert_eq!(
            ui.read(|shell, cx| shell.control_state(cx))["navigation"]["mode"],
            json!("live"),
            "Ctrl+2 shows Live after the focused control left"
        );
        press(ui, Command::ViewportBoard);
    }

    #[gpui_kit::test]
    fn collapsing_the_sidebar_from_its_focused_control_keeps_the_chords(cx: &mut TestAppContext) {
        let mut ui = the_gear_with_the_keyboard(cx);
        run(&mut ui, "sidebar.toggle", json!({})).unwrap();
        ui.advance(ui::motion::duration::GLIDE * 3);
        assert!(!ui.frame().contains("sidebar.settings"));
        assert!(
            ui.update(|shell, window, _| shell.focus.is_focused(window)),
            "the window has the keyboard"
        );
        chords_work(&mut ui);
    }

    #[gpui_kit::test]
    fn the_chord_that_hides_the_sidebar_keeps_the_chords(cx: &mut TestAppContext) {
        let mut ui = the_gear_with_the_keyboard(cx);
        press(&mut ui, Command::SidebarToggle);
        ui.advance(ui::motion::duration::GLIDE * 3);
        assert!(!ui.frame().contains("sidebar"), "the chord hides it");
        chords_work(&mut ui);
    }

    #[gpui_kit::test]
    fn closing_the_gallery_keeps_the_chords(cx: &mut TestAppContext) {
        let mut ui = mount_shell(cx);
        run(&mut ui, "gallery.open", json!({})).unwrap();
        ui.click("gallery.nav.buttons");
        ui.click("gallery.close");
        ui.frame();
        chords_work(&mut ui);
    }
}
