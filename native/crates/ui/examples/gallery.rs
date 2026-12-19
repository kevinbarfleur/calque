//! The component gallery in a window of its own: every section of the design
//! system, the same view the application opens with its `gallery.open`
//! command (see `ui::gallery`).
//!
//! Environment:
//! - `GALLERY_THEME`: dark | light
//! - `GALLERY_SECTION`: the key of the section to show first, such as
//!   `buttons` or `text_field`

use gpui_kit::*;
use ui::gallery::{Gallery, Section};
use ui::{ActiveTheme as _, Scheme, fonts, metrics, tokens::text};

/// The gallery on the window's ground: the example's window is opaque, so
/// the sections' column needs a surface under its tint.
struct Root {
    gallery: Entity<Gallery>,
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        div()
            .size_full()
            .bg(colors.surface)
            .font_family(fonts::SANS)
            .text_size(text::BODY.0)
            .line_height(text::BODY.1)
            .child(self.gallery.clone())
    }
}

fn main() {
    let scheme = match std::env::var("GALLERY_THEME").as_deref() {
        Ok("light") => Scheme::Light,
        _ => Scheme::Dark,
    };
    let section = std::env::var("GALLERY_SECTION")
        .ok()
        .and_then(|key| Section::from_key(key.trim()))
        .unwrap_or(Section::Tokens);
    application().run(move |cx| {
        gpui_kit::init(cx);
        ui::init(scheme, cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                metrics::WINDOW_SIZE,
                cx,
            ))),
            titlebar: Some(TitlebarOptions {
                title: Some("Component gallery".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        open_window(options, cx, move |_, cx| {
            let gallery = Gallery::standalone(cx);
            gallery.update(cx, |gallery, cx| gallery.select(section, cx));
            cx.new(|_| Root { gallery })
        })
        .detach_and_log_err(cx);
    });
}
