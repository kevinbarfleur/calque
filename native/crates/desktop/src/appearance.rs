//! The colour scheme of the whole application (SKN-01 to SKN-03, PLT-02).
//!
//! - The person chooses System, Light or Dark (SET-43, adapted to the
//!   desktop); the choice is a key of the interface store, default System,
//!   read before the first window (SKN-02, SET-69).
//! - System follows the operating system: its appearance is read at launch
//!   and again each time a window hears it change, which the toolkit reports
//!   on Windows (`ImmersiveColorSet`) and on macOS (the application's
//!   effective appearance) alike, so no platform code is needed here.
//! - Every scheme reaches the screen through [`ui::Theme::show`], the one
//!   entry point that installs our colours and realigns the toolkit's input,
//!   Markdown, caret and selection with them (D-059). Here the window root is
//!   freed on top, so the platform's backdrop shows behind the sidebar.
//! - A change while the application runs crossfades every colour over
//!   240 ms, and is instant under reduced motion (README default 47,
//!   conflict C9). A newer change starts from the colours on screen, so an
//!   interrupted crossfade never jumps.
//!
//! The backdrop behind the sidebar is the platform's blur of whatever lies
//! behind the window (`WindowBackgroundAppearance::Blurred`, an acrylic
//! blur with no tint of its own on Windows). The scheme reaches it through
//! the sidebar's tint, a token of the theme, so it crossfades with the rest.

#[cfg(test)]
mod tests;

use crate::shell::Shell;
use crate::store::{self, Key};
use futures::channel::oneshot;
use gpui_kit::component::Theme as Toolkit;
use gpui_kit::{App, Global, WindowAppearance, transparent_black};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::Duration;
use ui::motion::{Progress, Timing, curve, duration};
use ui::{ActiveTheme as _, Colors, Scheme};

/// How often a crossfade draws its next frame: about one frame of a 60 Hz
/// display. The pace comes from the clock and [`duration::SCHEME`], so a
/// late tick only skips a frame.
const FADE_TICK: Duration = Duration::from_millis(16);

/// The person's choice of scheme (SKN-02).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preference {
    /// The operating system's scheme, followed live.
    #[default]
    System,
    Light,
    Dark,
}

impl Preference {
    pub const ALL: [Preference; 3] = [Self::System, Self::Light, Self::Dark];

    /// Reads `system`, `light` or `dark`, as the store and the command line
    /// write them.
    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|preference| preference.key() == value.trim().to_ascii_lowercase())
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// The choice that shows `scheme` whatever the system says.
    pub fn of(scheme: Scheme) -> Self {
        match scheme {
            Scheme::Dark => Self::Dark,
            Scheme::Light => Self::Light,
        }
    }
}

/// The stored choice: an unknown value reads as System (SKN-02).
pub const PREFERENCE: Key<Preference> = Key::new("appearance", Preference::default);

/// The scheme to show for a choice, given the system's.
pub fn resolve(preference: Preference, system: Scheme) -> Scheme {
    match preference {
        Preference::System => system,
        Preference::Light => Scheme::Light,
        Preference::Dark => Scheme::Dark,
    }
}

/// The scheme of an appearance the platform reports: dark or vibrant dark
/// is dark, anything else is light (SKN-01).
pub fn scheme_of(appearance: WindowAppearance) -> Scheme {
    match appearance {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Scheme::Dark,
        WindowAppearance::Light | WindowAppearance::VibrantLight => Scheme::Light,
    }
}

/// What the application shows and why.
struct Appearance {
    /// The operating system's scheme, as last heard.
    system: Scheme,
    /// The scheme shown, or arriving while a crossfade runs.
    target: Scheme,
    fade: Option<Fade>,
    /// Counts switches, so a crossfade's frames stop once a newer switch
    /// took over.
    generation: u64,
    /// Callers waiting for the crossfade to end.
    waiting: Vec<oneshot::Sender<()>>,
}

impl Global for Appearance {}

/// A crossfade in flight: the colours it left and how far it is.
struct Fade {
    from: Colors,
    progress: Progress,
}

/// Shows the scheme the person chose, or the system's, before the first
/// window opens, and follows the system from then on. Call once, after the
/// toolkit, the design system's fonts and the store are ready.
pub fn install(cx: &mut App) {
    let system = scheme_of(cx.window_appearance());
    let scheme = resolve(store::get(&PREFERENCE, cx), system);
    cx.set_global(Appearance {
        system,
        target: scheme,
        fade: None,
        generation: 0,
        waiting: Vec::new(),
    });
    show(ui::Theme::new(scheme), cx);
    // Every window of the application hears the system change, whoever
    // opens it.
    cx.observe_new::<Shell>(|_, window, _| {
        if let Some(window) = window {
            window
                .observe_window_appearance(|window, cx| {
                    system_changed(scheme_of(window.appearance()), cx)
                })
                .detach();
        }
    })
    .detach();
}

/// Shows `scheme` at once, with no crossfade and without touching the
/// person's choice: for tests that set the scene in one scheme.
#[cfg(test)]
pub fn apply(scheme: Scheme, cx: &mut App) {
    if let Some(state) = state_mut(cx) {
        state.target = scheme;
        state.generation += 1;
    }
    finish(cx);
    show(ui::Theme::new(scheme), cx);
}

/// The person's choice now.
pub fn preference(cx: &App) -> Preference {
    store::get(&PREFERENCE, cx)
}

/// Stores the person's choice and shows what it resolves to.
pub fn choose(preference: Preference, cx: &mut App) {
    store::set(&PREFERENCE, preference, cx);
    let system = match cx.try_global::<Appearance>() {
        Some(state) => state.system,
        None => scheme_of(cx.window_appearance()),
    };
    switch(resolve(preference, system), cx);
}

/// The operating system now shows `system`: followed when the person
/// chose System.
pub fn system_changed(system: Scheme, cx: &mut App) {
    match state_mut(cx) {
        Some(state) if state.system != system => state.system = system,
        _ => return,
    }
    log::info!("the system scheme is now {system:?}");
    switch(resolve(preference(cx), system), cx);
}

/// A receiver that resolves once no crossfade runs: at once when none does.
pub fn settled(cx: &mut App) -> oneshot::Receiver<()> {
    let (done, receiver) = oneshot::channel();
    match state_mut(cx) {
        Some(state) if state.fade.is_some() => state.waiting.push(done),
        _ => {
            let _ = done.send(());
        }
    }
    receiver
}

/// The scheme settings as the control surface's `state.get` reports them,
/// under `settings`: the scheme shown (or arriving), the person's choice,
/// the system's scheme, the scheme the toolkit's own widgets paint in
/// (D-059), and whether a crossfade runs.
pub fn control_state(cx: &App) -> Value {
    let name = |scheme: Scheme| Preference::of(scheme).key();
    let state = cx.try_global::<Appearance>();
    let toolkit = cx.try_global::<Toolkit>().map(|toolkit| {
        if toolkit.is_dark() {
            Scheme::Dark
        } else {
            Scheme::Light
        }
    });
    json!({
        "scheme": name(cx.theme().scheme),
        "appearance": preference(cx).key(),
        "system_scheme": state.map(|state| name(state.system)),
        "toolkit_scheme": toolkit.map(name),
        "scheme_fading": state.is_some_and(|state| state.fade.is_some()),
    })
}

fn state_mut(cx: &mut App) -> Option<&mut Appearance> {
    cx.has_global::<Appearance>()
        .then(|| cx.global_mut::<Appearance>())
}

/// Moves the screen to `target`: a crossfade from the colours on screen,
/// or a cut under reduced motion.
fn switch(target: Scheme, cx: &mut App) {
    let Some(state) = state_mut(cx) else {
        show(ui::Theme::new(target), cx);
        return;
    };
    if state.target == target {
        return;
    }
    state.target = target;
    state.generation += 1;
    let generation = state.generation;
    // A colour change is a fade, which reduced motion would let play; the
    // adopted default asks for a cut instead, as the reference's web build
    // does (MOT-36): the whole window changing at once is what the setting
    // asks to spare.
    if ui::motion::reduced(cx) {
        finish(cx);
        show(ui::Theme::new(target), cx);
        return;
    }
    let from = cx.theme().colors;
    let now = cx.background_executor().now();
    let mut progress = Progress::at(0., now);
    progress.head_for(1., &Timing::new(duration::SCHEME, curve::EASE_IN_OUT), now);
    if let Some(state) = state_mut(cx) {
        state.fade = Some(Fade { from, progress });
    }
    // The first frame keeps the colours and takes the new scheme, so the
    // toolkit loads its palette once, here, and every frame after it blends.
    show(
        ui::Theme {
            scheme: target,
            colors: from,
        },
        cx,
    );
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(FADE_TICK).await;
            if cx.update(|cx| step(generation, cx)) {
                break;
            }
        }
    })
    .detach();
}

/// Draws one frame of the crossfade `generation`. Returns true once it is
/// over, or once a newer switch took over.
fn step(generation: u64, cx: &mut App) -> bool {
    let Some(state) = cx.try_global::<Appearance>() else {
        return true;
    };
    if state.generation != generation {
        return true;
    }
    let Some(fade) = &state.fade else {
        return true;
    };
    let now = cx.background_executor().now();
    let target = state.target;
    if !fade.progress.is_moving(now) {
        finish(cx);
        show(ui::Theme::new(target), cx);
        return true;
    }
    let colors = Colors::blend(
        &fade.from,
        &ui::Theme::new(target).colors,
        fade.progress.value(now),
    );
    show(
        ui::Theme {
            scheme: target,
            colors,
        },
        cx,
    );
    false
}

/// Ends the crossfade, if one runs, and tells whoever waits for it.
fn finish(cx: &mut App) {
    if let Some(state) = state_mut(cx) {
        state.fade = None;
        for done in state.waiting.drain(..) {
            let _ = done.send(());
        }
    }
}

/// Installs `theme` everywhere, then frees the window root.
fn show(theme: ui::Theme, cx: &mut App) {
    ui::Theme::show(theme, cx);
    free_root(cx);
}

/// The toolkit's root paints its background token under every window; ours
/// is transparent, so the backdrop shows behind the sidebar. Loading the
/// toolkit's palette for a scheme sets it again, so it is cleared after
/// every switch.
fn free_root(cx: &mut App) {
    if cx.has_global::<Toolkit>() {
        Toolkit::global_mut(cx).tokens.background = transparent_black().into();
    }
}
