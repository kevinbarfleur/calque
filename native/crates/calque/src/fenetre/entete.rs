//! Le haut de la fenêtre : ce qui la déplace, et ses trois boutons.
//!
//! Avant un clic, Windows demande ce qu'il y a sous le curseur, et prend la première zone marquée
//! « déplacer » qu'il trouve. Un bouton dessiné dans une telle zone ne recevrait donc jamais son clic.
//! Seuls les espaces vides sont marqués, et chaque commande est posée entre eux.

use gpui_kit::accesskit::Role;
use gpui_kit::component::{ActiveTheme as _, GlobalState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Div, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement as _, Pixels,
    RenderOnce, StatefulInteractiveElement as _, Styled as _, Window, WindowControlArea, div,
};
use ui::{Glyph, IconName};

/// La hauteur de l'en-tête de chaque colonne.
pub const HAUTEUR: Pixels = ui::metrics::TITLE_BAR;

pub trait Deplace: InteractiveElement + Sized {
    /// Marque un espace vide : on y attrape la fenêtre.
    fn deplace(self) -> Self;
}

impl<E: InteractiveElement> Deplace for E {
    fn deplace(self) -> Self {
        self.window_control_area(WindowControlArea::Drag)
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                GlobalState::suppress_text_selection(cx)
            })
    }
}

/// Un espace vide de l'en-tête.
pub fn vide(largeur: Pixels) -> Div {
    div().w(largeur).h_full().flex_none().deplace()
}

pub trait DansLEntete: IntoElement + Sized {
    /// Pose une commande au milieu de la hauteur, avec du vide au-dessus et en dessous.
    fn dans_l_entete(self) -> Div;
}

impl<E: IntoElement> DansLEntete for E {
    fn dans_l_entete(self) -> Div {
        let vide = || div().flex_1().deplace();
        div()
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .child(vide())
            .child(self)
            .child(vide())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bouton {
    Reduire,
    Agrandir,
    Retablir,
    Fermer,
}

impl Bouton {
    fn cle(self) -> &'static str {
        match self {
            Self::Reduire => "fenetre.reduire",
            Self::Agrandir | Self::Retablir => "fenetre.agrandir",
            Self::Fermer => "fenetre.fermer",
        }
    }

    fn nom(self) -> &'static str {
        match self {
            Self::Reduire => "Réduire",
            Self::Agrandir => "Agrandir",
            Self::Retablir => "Rétablir",
            Self::Fermer => "Fermer",
        }
    }

    fn icone(self) -> IconName {
        match self {
            Self::Reduire => IconName::WindowMinimize,
            Self::Agrandir => IconName::WindowMaximize,
            Self::Retablir => IconName::WindowRestore,
            Self::Fermer => IconName::WindowClose,
        }
    }

    fn zone(self) -> WindowControlArea {
        match self {
            Self::Reduire => WindowControlArea::Min,
            Self::Agrandir | Self::Retablir => WindowControlArea::Max,
            Self::Fermer => WindowControlArea::Close,
        }
    }
}

/// Réduire, agrandir, fermer : au bord droit de la fenêtre.
#[derive(IntoElement)]
pub struct BoutonsDeFenetre;

impl RenderOnce for BoutonsDeFenetre {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let milieu = if window.is_maximized() {
            Bouton::Retablir
        } else {
            Bouton::Agrandir
        };
        div()
            .flex()
            .flex_none()
            .h_full()
            .children([Bouton::Reduire, milieu, Bouton::Fermer].map(|bouton| dessiner(bouton, cx)))
    }
}

fn dessiner(bouton: Bouton, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let (fond, presse): (Hsla, Hsla) = if bouton == Bouton::Fermer {
        (theme.danger, theme.danger_active)
    } else {
        (theme.secondary_hover, theme.secondary_active)
    };
    div()
        .id(bouton.cle())
        .role(Role::Button)
        .aria_label(bouton.nom())
        .flex()
        .w(HAUTEUR)
        .h_full()
        .flex_none()
        .items_center()
        .justify_center()
        .hover(move |style| style.bg(fond))
        .active(move |style| style.bg(presse))
        .occlude()
        .when(cfg!(windows), |element| {
            element.window_control_area(bouton.zone())
        })
        .when(!cfg!(windows), |element| {
            element.on_click(move |_, window, _| match bouton {
                Bouton::Reduire => window.minimize_window(),
                Bouton::Agrandir | Bouton::Retablir => window.zoom_window(),
                Bouton::Fermer => window.remove_window(),
            })
        })
        .child(Glyph::WINDOW.icon(bouton.icone(), theme.foreground))
}
