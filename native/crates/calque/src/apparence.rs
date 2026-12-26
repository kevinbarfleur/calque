//! Clair ou sombre : le choix fait dans Calque, ou celui de Windows.

use crate::reglages::{self, Couleurs};
use crate::systeme;
use gpui_kit::component::Theme as Outils;
use gpui_kit::{App, Global, Window, WindowAppearance, transparent_black};
use ui::Scheme;

/// Ce que dit le système.
struct Systeme(Scheme);

impl Global for Systeme {}

fn lire(apparence: WindowAppearance) -> Scheme {
    match apparence {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Scheme::Dark,
        WindowAppearance::Light | WindowAppearance::VibrantLight => Scheme::Light,
    }
}

/// Pose les couleurs avant la première image. À appeler une fois, après les réglages.
pub fn installer(cx: &mut App) {
    let systeme = lire(cx.window_appearance());
    cx.set_global(Systeme(systeme));
    montrer(cx);
}

/// Suit Windows tant que la fenêtre vit.
pub fn suivre(window: &mut Window) {
    // Donnée avant la première image, l'icône ne tient pas.
    window.on_next_frame(|window, _| systeme::choisir_l_icone(window));
    window
        .observe_window_appearance(|window, cx| {
            systeme::choisir_l_icone(window);
            let systeme = lire(window.appearance());
            if cx.global::<Systeme>().0 != systeme {
                cx.set_global(Systeme(systeme));
                montrer(cx);
            }
        })
        .detach();
}

pub fn choisir(couleurs: Couleurs, cx: &mut App) {
    reglages::changer(cx, |reglages| reglages.couleurs = couleurs);
    montrer(cx);
}

fn montrer(cx: &mut App) {
    let teinte = match reglages::lus(cx).couleurs {
        Couleurs::Systeme => cx.global::<Systeme>().0,
        Couleurs::Clair => Scheme::Light,
        Couleurs::Sombre => Scheme::Dark,
    };
    ui::Theme::show(ui::Theme::new(teinte), cx);
    // Le fond de la fenêtre reste transparent : le flou de Windows se voit derrière la liste.
    if cx.has_global::<Outils>() {
        Outils::global_mut(cx).tokens.background = transparent_black().into();
    }
    cx.refresh_windows();
}
