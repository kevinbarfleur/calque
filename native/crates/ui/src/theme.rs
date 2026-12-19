//! Colour by role, for the dark and light schemes.
//!
//! Dark is the tuned scheme. The palette is neutral: emphasis comes from
//! contrast, the primary action is monochrome, and hue is reserved for state
//! and for code. Interactive states are washes of one ink over whatever lies
//! beneath, so a control reads the same on an opaque surface and on the
//! translucent sidebar.
//!
//! Every role is a typed field or a typed choice ([`Status`], [`Elevation`]),
//! so a misspelt role fails to compile instead of painting nothing.
//!
//! - Grounds and text: `surface`, `raised`, `overlay`, `sidebar_tint`, `text*`.
//! - Ink: `ink`, its [`StateLadder`], `hairline` and `placeholder`; the
//!   loading roles `sheen` and `loader`.
//! - Status hues, each with a tint and a strong step: [`Colors::hue`].
//! - The stage, the transcript's own colours: [`Stage`].
//! - Raised surfaces and their shadows: [`Elevation`], [`Elevate`].

use crate::tokens::elevation::{self as geometry, Layer};
use gpui_kit::component::highlighter::HighlightTheme;
use gpui_kit::{App, BoxShadow, Global, Hsla, Rgba, Styled, point, px, rgb};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scheme {
    #[default]
    Dark,
    Light,
}

/// Opacity of the ink wash for each interactive state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StateLadder {
    pub hover: f32,
    pub pressed: f32,
    pub selected: f32,
    /// A selection while the window is in the background: still there, but
    /// quieter, so the window in front is the one that reads as active.
    pub selected_inactive: f32,
    /// A filled control at rest, and the track behind a segmented control.
    pub plate: f32,
    pub plate_hover: f32,
    pub plate_pressed: f32,
    /// How far a solid control, such as the primary action, moves toward its own label colour.
    pub solid_hover: f32,
    pub solid_pressed: f32,
    /// The track of a switch that is off. It must stay visible under a light thumb.
    pub track: f32,
    pub track_hover: f32,
}

/// A state that a hue stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The agent waits for the person.
    Waiting,
    Progress,
    Success,
    Danger,
}

impl Status {
    pub const ALL: [Status; 4] = [
        Status::Waiting,
        Status::Progress,
        Status::Success,
        Status::Danger,
    ];
}

/// One status hue in its three strengths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hue {
    /// Dots, marks and short text on a neutral ground.
    pub solid: Hsla,
    /// A quiet plate of the hue, such as the disc behind a toast's icon or a badge.
    pub tint: Hsla,
    /// Text and icons on the tint, and the hover of a solid fill of the hue.
    pub strong: Hsla,
}

/// The transcript's own colours: code, rules and syntax. Code plates and rules
/// are washes, so they sit on any ground; syntax hues reach 4.5:1 on the code
/// plate in both schemes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    /// The person's own message.
    pub bubble: Hsla,
    /// Rules between blocks, table borders and the edge of a code block.
    pub rule: Hsla,
    /// The plate of a code block, of inline code and of a table's head.
    pub code_plate: Hsla,
    /// The header strip of a code block, a step above its plate.
    pub code_header: Hsla,
    /// The rules inside a code block, such as under its header.
    pub code_rule: Hsla,
    /// A file named in a reply.
    pub file_chip: Hsla,
    pub link: Hsla,
    pub comment: Hsla,
    pub keyword: Hsla,
    pub string: Hsla,
    pub number: Hsla,
    pub type_name: Hsla,
    pub function: Hsla,
    pub list_marker: Hsla,
    /// A line or word a change adds, and one it removes.
    pub added: Hsla,
    pub removed: Hsla,
}

/// How high a surface sits above the content, which sets its shadow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elevation {
    Tooltip,
    /// Chrome that floats over scrolling content: the jump button, toasts.
    Floating,
    /// Menus and popovers.
    Popover,
    /// Dialogs and the palette, over a scrim.
    Dialog,
    /// The composer card floating over the end of the transcript: a step
    /// above the surface, with one soft shadow (CMP-02).
    Composer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    /// The opaque ground of the main content.
    pub surface: Hsla,
    /// Panels and cards resting on the surface.
    pub raised: Hsla,
    /// Menus, popovers, dialogs and floating chrome.
    pub overlay: Hsla,
    /// The tint laid over the window material behind the sidebar.
    pub sidebar_tint: Hsla,
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub text_tertiary: Hsla,
    /// The colour every state wash and hairline is made of.
    pub ink: Hsla,
    pub state: StateLadder,
    /// Opacity of a one pixel edge. Edges need more ink than plates on a bright field.
    pub hairline: f32,
    /// Opacity of a placeholder bar or plate standing in for content that loads.
    pub placeholder: f32,
    /// How far a loading surface's sheen moves the placeholder's opacity at
    /// its middle: brighter in both schemes, so up for the dark scheme's
    /// white ink and down for the light scheme's black ink (MOT-41).
    pub sheen: f32,
    /// The ink of the loader. The reference draws it in
    /// `rgb(61, 61, 66)` at 0.85 in light and `rgb(235, 235, 245)` at 0.9 in
    /// dark (PRM-55); ours is the text colour, as F-019 built it, until the
    /// owner chooses (task-136).
    pub loader: Hsla,
    pub focus_ring: Hsla,
    pub primary: Hsla,
    pub primary_ink: Hsla,
    /// The selected segment of a segmented control, and the shadow that lifts it.
    pub indicator: Hsla,
    pub indicator_shadow: Hsla,
    /// The thumb of a switch that is off.
    pub thumb: Hsla,
    /// The veil drawn behind a modal surface.
    pub scrim: Hsla,
    /// The veil behind the image viewer: dark in both schemes, so an
    /// image reads as it is (F-104).
    pub viewer_scrim: Hsla,
    /// The shadow under tooltips, floating chrome, menus and popovers.
    pub elevation: Hsla,
    /// The two shadows under a dialog: the wide key shadow, then the contact shadow.
    pub elevation_high: [Hsla; 2],
    /// The one soft shadow under the composer card (CMP-02).
    pub elevation_composer: Hsla,
    /// The solid of each status hue.
    pub waiting: Hsla,
    pub progress: Hsla,
    pub success: Hsla,
    pub danger: Hsla,
    /// Opacity of a status tint.
    pub status_tint: f32,
    /// How far a status hue's strong step moves from its solid toward the text.
    pub status_strong: f32,
    pub stage: Stage,
}

fn hex(value: u32) -> Hsla {
    Hsla::from(rgb(value))
}

fn with_alpha(color: Hsla, alpha: f32) -> Hsla {
    Hsla { a: alpha, ..color }
}

/// Mixes two colours in RGB, where 0 is `from` and 1 is `to`.
pub fn mix(from: Hsla, to: Hsla, amount: f32) -> Hsla {
    let (a, b) = (Rgba::from(from), Rgba::from(to));
    let blend = |x: f32, y: f32| x + (y - x) * amount.clamp(0., 1.);
    Hsla::from(Rgba {
        r: blend(a.r, b.r),
        g: blend(a.g, b.g),
        b: blend(a.b, b.b),
        a: blend(a.a, b.a),
    })
}

/// Lays `top` over an opaque `ground`, as the screen shows it.
pub fn over(top: Hsla, ground: Hsla) -> Hsla {
    let (top, ground) = (Rgba::from(top), Rgba::from(ground));
    let blend = |x: f32, y: f32| y + (x - y) * top.a;
    Hsla::from(Rgba {
        r: blend(top.r, ground.r),
        g: blend(top.g, ground.g),
        b: blend(top.b, ground.b),
        a: 1.,
    })
}

fn shadow(layer: Layer, color: Hsla) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), layer.offset_y),
        blur_radius: layer.blur,
        spread_radius: layer.spread,
        inset: false,
    }
}

impl Colors {
    pub fn dark() -> Self {
        let white = hex(0xffffff);
        let text = hex(0xededef);
        Self {
            surface: hex(0x131316),
            raised: hex(0x1b1b1e),
            overlay: hex(0x232327),
            sidebar_tint: with_alpha(hex(0x131316), 0.6),
            text,
            text_secondary: hex(0xa8a8b0),
            // Lighter than the previous application's value, which fell below 4.5:1 on overlays.
            text_tertiary: hex(0x8d8d96),
            ink: white,
            state: StateLadder {
                hover: 0.06,
                pressed: 0.11,
                selected: 0.10,
                selected_inactive: 0.06,
                plate: 0.07,
                plate_hover: 0.11,
                plate_pressed: 0.15,
                solid_hover: 0.10,
                solid_pressed: 0.18,
                track: 0.14,
                track_hover: 0.20,
            },
            hairline: 0.09,
            placeholder: 0.065,
            // MOT-41: 0.065 up to 0.097 at the band's middle.
            sheen: 0.032,
            loader: text,
            focus_ring: with_alpha(white, 0.36),
            primary: hex(0xededef),
            primary_ink: hex(0x18181b),
            indicator: with_alpha(white, 0.14),
            indicator_shadow: with_alpha(hex(0x000000), 0.28),
            thumb: hex(0xededef),
            scrim: with_alpha(hex(0x000000), 0.5),
            viewer_scrim: with_alpha(hex(0x000000), 0.9),
            elevation: with_alpha(hex(0x000000), 0.5),
            elevation_high: [
                with_alpha(hex(0x000000), 0.7),
                with_alpha(hex(0x000000), 0.5),
            ],
            elevation_composer: with_alpha(hex(0x000000), 0.4),
            waiting: hex(0xe0b15f),
            progress: hex(0x7fa9e6),
            success: hex(0x6dbf8b),
            danger: hex(0xe8776e),
            status_tint: 0.2,
            status_strong: 0.3,
            stage: Stage {
                bubble: with_alpha(white, 0.07),
                rule: with_alpha(white, 0.08),
                code_plate: with_alpha(white, 0.045),
                code_header: with_alpha(white, 0.075),
                code_rule: with_alpha(white, 0.12),
                file_chip: with_alpha(white, 0.06),
                link: hex(0x7fa9e6),
                comment: hex(0x8d8d96),
                keyword: hex(0xc4b4ff),
                string: hex(0x00d492),
                number: hex(0xfbbf9c),
                type_name: hex(0x7dd3fc),
                function: hex(0x7c86ff),
                list_marker: hex(0xa79dff),
                added: hex(0x00d492),
                removed: hex(0xff6467),
            },
        }
    }

    pub fn light() -> Self {
        let black = hex(0x000000);
        let night = hex(0x0f121c);
        let text = hex(0x18181b);
        Self {
            surface: hex(0xffffff),
            raised: hex(0xfbfbfc),
            overlay: hex(0xffffff),
            // The reference's light sidebar ground (SH-60), nearly opaque:
            // the window's backdrop is a blur of whatever lies behind it,
            // with no tint of its own on Windows, from a white page to a
            // black wallpaper. At 0.55 over black the resting row titles
            // fell to 1.7:1; see `the_light_sidebar_stays_readable`.
            sidebar_tint: with_alpha(hex(0xf6f6f7), 0.9),
            text,
            text_secondary: hex(0x5c5c66),
            text_tertiary: hex(0x71717a),
            ink: black,
            state: StateLadder {
                hover: 0.05,
                pressed: 0.09,
                selected: 0.065,
                selected_inactive: 0.04,
                plate: 0.055,
                plate_hover: 0.085,
                plate_pressed: 0.12,
                solid_hover: 0.14,
                solid_pressed: 0.24,
                track: 0.16,
                track_hover: 0.22,
            },
            hairline: 0.12,
            placeholder: 0.055,
            // MOT-41: 0.055 down to 0.030 at the band's middle.
            sheen: -0.025,
            loader: text,
            focus_ring: with_alpha(black, 0.32),
            primary: hex(0x18181b),
            primary_ink: hex(0xffffff),
            indicator: hex(0xffffff),
            indicator_shadow: with_alpha(black, 0.12),
            thumb: hex(0xffffff),
            scrim: with_alpha(hex(0x0a0c12), 0.28),
            viewer_scrim: with_alpha(hex(0x0a0c12), 0.9),
            elevation: with_alpha(black, 0.16),
            // A blue-black shadow reads as depth on white, where pure black reads as dirt.
            elevation_high: [with_alpha(night, 0.24), with_alpha(night, 0.12)],
            elevation_composer: with_alpha(night, 0.1),
            waiting: hex(0xa86a00),
            progress: hex(0x2563c9),
            success: hex(0x1d7f4f),
            danger: hex(0xc43a30),
            status_tint: 0.14,
            status_strong: 0.3,
            // The reference's light syntax hues fall under 4.5:1 on a code
            // plate; these are the darker steps of the same hues.
            stage: Stage {
                bubble: with_alpha(black, 0.055),
                rule: with_alpha(black, 0.10),
                code_plate: with_alpha(black, 0.06),
                code_header: with_alpha(black, 0.09),
                code_rule: with_alpha(black, 0.14),
                file_chip: with_alpha(black, 0.06),
                link: hex(0x2563c9),
                comment: hex(0x5c5c66),
                keyword: hex(0x7008e7),
                string: hex(0x047857),
                number: hex(0x9a3412),
                type_name: hex(0x0369a1),
                function: hex(0x4f39f6),
                list_marker: hex(0x6c61b2),
                added: hex(0x047857),
                removed: hex(0xc10007),
            },
        }
    }

    /// The ink at a given opacity, for a state fill.
    pub fn wash(&self, alpha: f32) -> Hsla {
        with_alpha(self.ink, alpha)
    }

    pub fn hairline(&self) -> Hsla {
        with_alpha(self.ink, self.hairline)
    }

    /// The fill of a placeholder bar or a loading plate.
    pub fn placeholder(&self) -> Hsla {
        with_alpha(self.ink, self.placeholder)
    }

    /// A status hue in its three strengths.
    pub fn hue(&self, status: Status) -> Hue {
        let solid = match status {
            Status::Waiting => self.waiting,
            Status::Progress => self.progress,
            Status::Success => self.success,
            Status::Danger => self.danger,
        };
        Hue {
            solid,
            tint: with_alpha(solid, self.status_tint),
            strong: mix(solid, self.text, self.status_strong),
        }
    }

    /// The shadow of a surface at `elevation`.
    pub fn shadow(&self, elevation: Elevation) -> Vec<BoxShadow> {
        match elevation {
            Elevation::Tooltip | Elevation::Floating => vec![shadow(geometry::LOW, self.elevation)],
            Elevation::Popover => vec![shadow(geometry::MEDIUM, self.elevation)],
            Elevation::Dialog => geometry::HIGH
                .into_iter()
                .zip(self.elevation_high)
                .map(|(layer, color)| shadow(layer, color))
                .collect(),
            Elevation::Composer => vec![shadow(geometry::COMPOSER, self.elevation_composer)],
        }
    }

    /// The fill of a surface at `elevation`: the overlay fill, except the
    /// composer card, a step above the transcript it floats over as the
    /// reference's is (CMP-02), not a menu's overlay.
    pub fn elevated_fill(&self, elevation: Elevation) -> Hsla {
        match elevation {
            Elevation::Composer => self.raised,
            Elevation::Tooltip | Elevation::Floating | Elevation::Popover | Elevation::Dialog => {
                self.overlay
            }
        }
    }

    /// The small shadow that lifts a switch thumb or the selected segment off its track.
    pub fn lift(&self) -> Vec<BoxShadow> {
        vec![shadow(geometry::LIFT, self.indicator_shadow)]
    }

    /// Every role on its way from `from` (0) to `to` (1): colours mixed,
    /// opacities interpolated. The frames of a scheme crossfade (MOT-36,
    /// README default 47). Each field is named, so a new role fails to
    /// compile until it is blended too.
    pub fn blend(from: &Colors, to: &Colors, amount: f32) -> Colors {
        let amount = amount.clamp(0., 1.);
        let c = |a: Hsla, b: Hsla| mix(a, b, amount);
        // Exact at both ends, so a finished blend holds the scheme's values.
        let n = |a: f32, b: f32| a * (1. - amount) + b * amount;
        let (s, t) = (&from.state, &to.state);
        let (f, g) = (&from.stage, &to.stage);
        Colors {
            surface: c(from.surface, to.surface),
            raised: c(from.raised, to.raised),
            overlay: c(from.overlay, to.overlay),
            sidebar_tint: c(from.sidebar_tint, to.sidebar_tint),
            text: c(from.text, to.text),
            text_secondary: c(from.text_secondary, to.text_secondary),
            text_tertiary: c(from.text_tertiary, to.text_tertiary),
            ink: c(from.ink, to.ink),
            state: StateLadder {
                hover: n(s.hover, t.hover),
                pressed: n(s.pressed, t.pressed),
                selected: n(s.selected, t.selected),
                selected_inactive: n(s.selected_inactive, t.selected_inactive),
                plate: n(s.plate, t.plate),
                plate_hover: n(s.plate_hover, t.plate_hover),
                plate_pressed: n(s.plate_pressed, t.plate_pressed),
                solid_hover: n(s.solid_hover, t.solid_hover),
                solid_pressed: n(s.solid_pressed, t.solid_pressed),
                track: n(s.track, t.track),
                track_hover: n(s.track_hover, t.track_hover),
            },
            hairline: n(from.hairline, to.hairline),
            placeholder: n(from.placeholder, to.placeholder),
            sheen: n(from.sheen, to.sheen),
            loader: c(from.loader, to.loader),
            focus_ring: c(from.focus_ring, to.focus_ring),
            primary: c(from.primary, to.primary),
            primary_ink: c(from.primary_ink, to.primary_ink),
            indicator: c(from.indicator, to.indicator),
            indicator_shadow: c(from.indicator_shadow, to.indicator_shadow),
            thumb: c(from.thumb, to.thumb),
            scrim: c(from.scrim, to.scrim),
            viewer_scrim: c(from.viewer_scrim, to.viewer_scrim),
            elevation: c(from.elevation, to.elevation),
            elevation_high: [
                c(from.elevation_high[0], to.elevation_high[0]),
                c(from.elevation_high[1], to.elevation_high[1]),
            ],
            elevation_composer: c(from.elevation_composer, to.elevation_composer),
            waiting: c(from.waiting, to.waiting),
            progress: c(from.progress, to.progress),
            success: c(from.success, to.success),
            danger: c(from.danger, to.danger),
            status_tint: n(from.status_tint, to.status_tint),
            status_strong: n(from.status_strong, to.status_strong),
            stage: Stage {
                bubble: c(f.bubble, g.bubble),
                rule: c(f.rule, g.rule),
                code_plate: c(f.code_plate, g.code_plate),
                code_header: c(f.code_header, g.code_header),
                code_rule: c(f.code_rule, g.code_rule),
                file_chip: c(f.file_chip, g.file_chip),
                link: c(f.link, g.link),
                comment: c(f.comment, g.comment),
                keyword: c(f.keyword, g.keyword),
                string: c(f.string, g.string),
                number: c(f.number, g.number),
                type_name: c(f.type_name, g.type_name),
                function: c(f.function, g.function),
                list_marker: c(f.list_marker, g.list_marker),
                added: c(f.added, g.added),
                removed: c(f.removed, g.removed),
            },
        }
    }
}

/// Draws an element as a raised surface: its elevation's fill (see
/// [`Colors::elevated_fill`]), a hairline edge and the shadow of its
/// elevation. The caller gives the shape (radius, padding).
pub trait Elevate: Styled + Sized {
    fn elevated(self, elevation: Elevation, colors: &Colors) -> Self {
        self.bg(colors.elevated_fill(elevation))
            .border_1()
            .border_color(colors.hairline())
            .shadow(colors.shadow(elevation))
    }
}

impl<E: Styled> Elevate for E {}

/// Paints the toolkit's Markdown with the stage: code plates, table heads,
/// rules, links and syntax. Call after the toolkit theme is loaded for the
/// scheme, then sync it, since the Markdown reads a copy made at sync time;
/// [`Theme::set`] and [`Theme::show`] do both.
///
/// The syntax colours wait in the toolkit's highlight theme: they show once a
/// highlighter is compiled in.
pub fn align_markdown(colors: &Colors, scheme: Scheme, theme: &mut gpui_kit::component::Theme) {
    let stage = colors.stage;
    theme.muted = stage.code_plate;
    // Inline code shares the code block's plate.
    theme.accent = stage.code_plate;
    theme.table_head = stage.code_header;
    theme.border = stage.rule;
    theme.link = stage.link;
    theme.link_hover = mix(stage.link, colors.text, colors.status_strong);
    if let Some(highlight) = highlight_theme(scheme, &stage) {
        theme.highlight_theme = Arc::new(highlight);
    }
}

/// The stage's syntax colours as the toolkit's highlight theme. The toolkit
/// builds its styles only through its theme format, so they go through it.
fn highlight_theme(scheme: Scheme, stage: &Stage) -> Option<HighlightTheme> {
    let style = |color: Hsla| serde_json::json!({ "color": color });
    let syntax = serde_json::json!({
        "keyword": style(stage.keyword),
        "tag": style(stage.keyword),
        "string": style(stage.string),
        "string.special": style(stage.string),
        "number": style(stage.number),
        "boolean": style(stage.number),
        "constant": style(stage.number),
        "type": style(stage.type_name),
        "constructor": style(stage.type_name),
        "function": style(stage.function),
        "comment": style(stage.comment),
        "comment_doc": style(stage.comment),
        "punctuation.list_marker": style(stage.list_marker),
        "link_text": style(stage.link),
        "link_uri": style(stage.link),
    });
    let name = match scheme {
        Scheme::Dark => "stage-dark",
        Scheme::Light => "stage-light",
    };
    serde_json::from_value(serde_json::json!({
        "name": name,
        "style": { "syntax": syntax },
    }))
    .ok()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub scheme: Scheme,
    pub colors: Colors,
}

impl Global for Theme {}

impl Theme {
    pub fn new(scheme: Scheme) -> Self {
        let colors = match scheme {
            Scheme::Dark => Colors::dark(),
            Scheme::Light => Colors::light(),
        };
        Self { scheme, colors }
    }

    /// Installs the theme for a scheme everywhere and redraws every window:
    /// the one entry point of a scheme change (SKN-03), so no caller can
    /// switch our colours and leave the toolkit's widgets behind (D-059).
    pub fn set(scheme: Scheme, cx: &mut App) {
        Self::show(Self::new(scheme), cx);
    }

    /// Installs `theme`, which may be a blend on its way from one scheme to
    /// the other (see [`Colors::blend`]), and aligns the toolkit with it.
    pub fn show(theme: Theme, cx: &mut App) {
        cx.set_global(theme);
        align_toolkit(&theme, cx);
        cx.refresh_windows();
    }
}

/// Aligns the toolkit's own widgets with `theme`: its input (glyphs, caret,
/// selection) and its Markdown read the toolkit's theme, not ours. The
/// toolkit's palette is loaded only when its mode changes, so a crossfade
/// realigns every frame without reloading it. Without the toolkit (a test
/// of our tokens alone) there is nothing to align.
fn align_toolkit(theme: &Theme, cx: &mut App) {
    use gpui_kit::component::{Theme as Toolkit, ThemeMode};
    if !cx.has_global::<Toolkit>() {
        return;
    }
    let dark = theme.scheme == Scheme::Dark;
    if Toolkit::global(cx).mode.is_dark() != dark {
        let mode = if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        };
        Toolkit::change(mode, None, cx);
    }
    let colors = theme.colors;
    let toolkit = Toolkit::global_mut(cx);
    // The toolkit's root paints this under every window: our ground. A
    // window that shows a backdrop through its views clears it.
    toolkit.tokens.background = colors.surface.into();
    toolkit.font_family = crate::fonts::SANS.into();
    toolkit.mono_font_family = crate::fonts::MONO.into();
    toolkit.foreground = colors.text;
    toolkit.muted_foreground = colors.text_secondary;
    toolkit.caret = colors.text;
    toolkit.selection = colors.wash(colors.state.plate_pressed);
    align_markdown(&colors, theme.scheme, toolkit);
    // The Markdown and the Base widgets read copies made at sync time; an
    // edit through `global_mut` reaches them only through this sync.
    Toolkit::sync_base(cx);
}

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::HighlightStyle;

    fn luminance(color: Hsla) -> f32 {
        let rgba = Rgba::from(color);
        let channel = |value: f32| {
            if value <= 0.03928 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(rgba.r) + 0.7152 * channel(rgba.g) + 0.0722 * channel(rgba.b)
    }

    fn contrast(first: Hsla, second: Hsla) -> f32 {
        let (a, b) = (luminance(first), luminance(second));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn schemes() -> [(Scheme, Colors); 2] {
        [
            (Scheme::Dark, Colors::dark()),
            (Scheme::Light, Colors::light()),
        ]
    }

    #[test]
    fn text_meets_contrast_on_every_ground() {
        for colors in [Colors::dark(), Colors::light()] {
            for ground in [colors.surface, colors.raised, colors.overlay] {
                assert!(
                    contrast(colors.text, ground) >= 7.,
                    "primary text on {ground:?}"
                );
                assert!(
                    contrast(colors.text_secondary, ground) >= 4.5,
                    "secondary text on {ground:?}"
                );
                assert!(
                    contrast(colors.text_tertiary, ground) >= 4.5,
                    "tertiary text on {ground:?}"
                );
            }
            assert!(
                contrast(colors.primary_ink, colors.primary) >= 7.,
                "label on the primary action"
            );
        }
    }

    /// The light sidebar lies over whatever is behind the window, from a
    /// white page to a black wallpaper; a Light choice on a dark system
    /// makes the dark end common. Over white every ink reads at 4.5:1; over
    /// black the text and the resting row titles (secondary) still do, and
    /// the tertiary values keep 3:1.
    #[test]
    fn the_light_sidebar_stays_readable() {
        let colors = Colors::light();
        let on_white = over(colors.sidebar_tint, hex(0xffffff));
        let on_black = over(colors.sidebar_tint, hex(0x000000));
        for (role, ink) in [
            ("text", colors.text),
            ("secondary", colors.text_secondary),
            ("tertiary", colors.text_tertiary),
        ] {
            let ratio = contrast(ink, on_white);
            assert!(ratio >= 4.5, "{role} over white at {ratio:.2}:1");
        }
        for (role, ink, floor) in [
            ("text", colors.text, 7.),
            ("secondary", colors.text_secondary, 4.5),
            ("tertiary", colors.text_tertiary, 3.),
        ] {
            let ratio = contrast(ink, on_black);
            assert!(ratio >= floor, "{role} over black at {ratio:.2}:1");
        }
        // Still a step below the content's white, as the reference's.
        assert!(contrast(on_white, colors.surface) > 1.01);
    }

    #[test]
    fn each_state_is_stronger_than_the_one_before() {
        for colors in [Colors::dark(), Colors::light()] {
            let state = colors.state;
            assert!(state.hover < state.pressed);
            assert!(state.plate < state.plate_hover && state.plate_hover < state.plate_pressed);
            assert!(state.solid_hover < state.solid_pressed);
            assert!(state.track < state.track_hover);
            assert!(
                state.selected > state.hover,
                "selection must outrank a passing hover"
            );
            assert!(
                0. < state.selected_inactive && state.selected_inactive < state.selected,
                "a background window keeps its selection, quieter"
            );
        }
    }

    #[test]
    fn edges_carry_more_ink_in_light() {
        assert!(Colors::light().hairline > Colors::dark().hairline);
    }

    #[test]
    fn mix_interpolates_between_its_ends() {
        let (black, white) = (hex(0x000000), hex(0xffffff));
        assert_eq!(Rgba::from(mix(black, white, 0.)), Rgba::from(black));
        assert_eq!(Rgba::from(mix(black, white, 1.)), Rgba::from(white));
        assert!((Rgba::from(mix(black, white, 0.5)).r - 0.5).abs() < 0.01);
    }

    #[test]
    fn over_composes_a_wash_on_its_ground() {
        let ground = hex(0x000000);
        let half = with_alpha(hex(0xffffff), 0.5);
        let composed = Rgba::from(over(half, ground));
        assert!((composed.r - 0.5).abs() < 0.01 && composed.a == 1.);
        assert_eq!(
            Rgba::from(over(hex(0xff0000), ground)),
            Rgba::from(hex(0xff0000))
        );
    }

    #[test]
    fn the_placeholder_fill_is_the_reference_wash() {
        assert_eq!(Colors::light().placeholder().a, 0.055);
        assert_eq!(Colors::dark().placeholder().a, 0.065);
        for colors in [Colors::dark(), Colors::light()] {
            assert_eq!(
                Hsla {
                    a: 1.,
                    ..colors.placeholder()
                },
                colors.ink
            );
        }
    }

    /// The roles taken over from the loader and the skeleton (task-136).
    #[test]
    fn the_moved_loading_roles_are_kept() {
        let (dark, light) = (Colors::dark(), Colors::light());
        // MOT-41: the band's middle at 0.097 in dark and 0.030 in light.
        assert_eq!((dark.sheen, light.sheen), (0.032, -0.025));
        assert!((dark.placeholder + dark.sheen - 0.097).abs() < 1e-6);
        assert!((light.placeholder + light.sheen - 0.030).abs() < 1e-6);
        // Within half a level of 8-bit colour of the one share of the fill
        // the skeleton drew with before (0.47).
        for colors in [dark, light] {
            let shared = 0.47 * colors.placeholder * colors.sheen.signum();
            assert!((colors.sheen - shared).abs() < 0.5 / 255., "{colors:?}");
        }
        // The loader is drawn in the text colour, as it was.
        assert_eq!(dark.loader, dark.text);
        assert_eq!(light.loader, light.text);
    }

    #[test]
    fn every_status_hue_has_a_readable_strong_step_on_its_tint() {
        for (_, colors) in schemes() {
            for status in Status::ALL {
                let hue = colors.hue(status);
                for ground in [colors.surface, colors.overlay] {
                    let plate = over(hue.tint, ground);
                    assert!(
                        contrast(hue.strong, plate) >= 4.5,
                        "{status:?} strong on its tint over {ground:?}"
                    );
                    assert!(
                        contrast(hue.strong, ground) >= 4.5,
                        "{status:?} strong on {ground:?}"
                    );
                    // The tint must read as the hue, not vanish into the ground.
                    assert!(contrast(plate, ground) > 1.05, "{status:?} tint");
                }
                assert_ne!(hue.strong, hue.solid, "{status:?}");
                assert_eq!(Hsla { a: 1., ..hue.tint }, hue.solid);
            }
        }
    }

    #[test]
    fn code_on_the_stage_reaches_four_and_a_half_to_one() {
        for (scheme, colors) in schemes() {
            let stage = colors.stage;
            let body = over(stage.code_plate, colors.surface);
            for (role, color) in [
                ("comment", stage.comment),
                ("keyword", stage.keyword),
                ("string", stage.string),
                ("number", stage.number),
                ("type", stage.type_name),
                ("function", stage.function),
                ("list marker", stage.list_marker),
                ("added", stage.added),
                ("removed", stage.removed),
                ("link", stage.link),
                ("text", colors.text),
            ] {
                let ratio = contrast(color, body);
                assert!(ratio >= 4.5, "{scheme:?} {role} at {ratio:.2}:1");
            }
            // The header strip carries the language label and the copy action.
            let header = over(stage.code_header, colors.surface);
            for color in [colors.text, colors.text_secondary] {
                assert!(contrast(color, header) >= 4.5, "{scheme:?} header label");
            }
        }
    }

    #[test]
    fn a_code_header_sits_a_step_above_its_plate() {
        for (_, colors) in schemes() {
            let stage = colors.stage;
            assert!(stage.code_plate.a < stage.code_header.a);
            assert!(stage.code_header.a < stage.code_rule.a);
        }
    }

    #[test]
    fn elevation_recipes_match_the_reference() {
        let recipe = |shadows: Vec<BoxShadow>| -> Vec<(f32, f32, f32)> {
            shadows
                .iter()
                .map(|shadow| {
                    assert_eq!(shadow.offset.x, px(0.));
                    assert!(!shadow.inset);
                    (
                        shadow.offset.y.as_f32(),
                        shadow.blur_radius.as_f32(),
                        shadow.spread_radius.as_f32(),
                    )
                })
                .collect()
        };
        for (_, colors) in schemes() {
            assert_eq!(recipe(colors.shadow(Elevation::Tooltip)), [(4., 12., -2.)]);
            assert_eq!(recipe(colors.shadow(Elevation::Floating)), [(4., 12., -2.)]);
            assert_eq!(recipe(colors.shadow(Elevation::Popover)), [(8., 24., -4.)]);
            assert_eq!(
                recipe(colors.shadow(Elevation::Dialog)),
                [(24., 64., -12.), (8., 24., -8.)]
            );
            assert_eq!(recipe(colors.lift()), [(1., 2., 0.)]);
            let dialog = colors.shadow(Elevation::Dialog);
            assert!(dialog[0].color.a > dialog[1].color.a);
            // CMP-02: `0 4px 10px -5px`, one layer.
            assert_eq!(recipe(colors.shadow(Elevation::Composer)), [(4., 10., -5.)]);
            assert_eq!(colors.elevated_fill(Elevation::Composer), colors.raised);
            for level in [
                Elevation::Tooltip,
                Elevation::Floating,
                Elevation::Popover,
                Elevation::Dialog,
            ] {
                assert_eq!(colors.elevated_fill(level), colors.overlay);
            }
        }
        // CMP-02: black at 0.4 in dark, a blue-black at 0.1 in light.
        assert_eq!(Colors::dark().elevation_composer.a, 0.4);
        assert_eq!(Colors::light().elevation_composer.a, 0.1);
        assert_eq!(
            Colors::dark().elevation_high.map(|color| color.a),
            [0.7, 0.5]
        );
        assert_eq!(
            Colors::light().elevation_high.map(|color| color.a),
            [0.24, 0.12]
        );
    }

    #[test]
    fn the_toolkit_markdown_takes_the_stage() {
        for (scheme, colors) in schemes() {
            let mut theme = gpui_kit::component::Theme::default();
            align_markdown(&colors, scheme, &mut theme);
            let stage = colors.stage;
            assert_eq!(theme.muted, stage.code_plate);
            assert_eq!(theme.accent, stage.code_plate);
            assert_eq!(theme.table_head, stage.code_header);
            assert_eq!(theme.border, stage.rule);
            assert_eq!(theme.link, stage.link);
            let syntax = &theme.highlight_theme.style.syntax;
            for (style, color) in [
                (syntax.keyword, stage.keyword),
                (syntax.string, stage.string),
                (syntax.number, stage.number),
                (syntax.type_, stage.type_name),
                (syntax.function, stage.function),
                (syntax.comment, stage.comment),
            ] {
                let style = HighlightStyle::from(style.expect("the stage sets every role"));
                assert_eq!(style.color, Some(color), "{scheme:?}");
            }
        }
    }

    fn close(a: Hsla, b: Hsla) -> bool {
        let (a, b) = (Rgba::from(a), Rgba::from(b));
        [(a.r, b.r), (a.g, b.g), (a.b, b.b), (a.a, b.a)]
            .iter()
            .all(|(x, y)| (x - y).abs() < 1e-3)
    }

    #[test]
    fn a_blend_starts_on_one_scheme_and_lands_on_the_other() {
        let (dark, light) = (Colors::dark(), Colors::light());
        for (amount, expected) in [(0., &dark), (1., &light)] {
            let blend = Colors::blend(&dark, &light, amount);
            for (role, color, target) in [
                ("surface", blend.surface, expected.surface),
                ("sidebar", blend.sidebar_tint, expected.sidebar_tint),
                ("text", blend.text, expected.text),
                ("ink", blend.ink, expected.ink),
                (
                    "code plate",
                    blend.stage.code_plate,
                    expected.stage.code_plate,
                ),
                ("keyword", blend.stage.keyword, expected.stage.keyword),
                (
                    "dialog key",
                    blend.elevation_high[0],
                    expected.elevation_high[0],
                ),
            ] {
                assert!(close(color, target), "{role} at {amount}");
            }
            assert_eq!(blend.state, expected.state);
            assert_eq!(blend.hairline, expected.hairline);
            assert_eq!(blend.sheen, expected.sheen);
        }
        // Out of range amounts rest on the ends.
        assert!(close(Colors::blend(&dark, &light, 2.).text, light.text));
        assert!(close(Colors::blend(&dark, &light, -1.).text, dark.text));
    }

    #[test]
    fn a_blend_passes_through_the_middle_without_leaving_the_range() {
        let (dark, light) = (Colors::dark(), Colors::light());
        let half = Colors::blend(&dark, &light, 0.5);
        let mid = |a: f32, b: f32| (a + b) / 2.;
        let (d, l, h) = (
            Rgba::from(dark.surface),
            Rgba::from(light.surface),
            Rgba::from(half.surface),
        );
        assert!((h.r - mid(d.r, l.r)).abs() < 1e-3);
        assert!(
            (half.state.selected - mid(dark.state.selected, light.state.selected)).abs() < 1e-6
        );
        assert!((half.placeholder - mid(dark.placeholder, light.placeholder)).abs() < 1e-6);
        // Each frame lies between its ends, so nothing flashes past them.
        for step in 0..=10 {
            let frame = Colors::blend(&dark, &light, step as f32 / 10.);
            let text = Rgba::from(frame.text);
            let (from, to) = (Rgba::from(dark.text), Rgba::from(light.text));
            assert!(text.r <= from.r.max(to.r) + 1e-4 && text.r >= from.r.min(to.r) - 1e-4);
        }
    }
}
