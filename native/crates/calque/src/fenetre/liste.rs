//! La colonne de gauche : les sujets, rangés par ce qui presse.

use super::entete::{DansLEntete as _, Deplace as _, vide};
use super::mode_d_emploi::Chapitre;
use super::{Fenetre, entete};
use crate::apparence;
use crate::bibliotheque::{Bibliotheque, Etat, Sujet};
use crate::reglages::{self, Couleurs};
use crate::temps;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, StatefulInteractiveElement as _, Styled as _, div, px,
};
use jiff::Timestamp;
use ui::tokens::{dot, radius, space, text};
use ui::{
    ActiveTheme as _, Button, ControlSize, IconButton, IconName, ListRow, SectionLabel, Status,
};

pub const LARGEUR: Pixels = px(280.);

impl Fenetre {
    pub(super) fn colonne_liste(
        &mut self,
        biblio: &Bibliotheque,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let maintenant = Timestamp::now();
        let mut groupes: Vec<AnyElement> = Vec::new();
        for etat in Etat::TOUS {
            let sujets: Vec<&Sujet> = biblio
                .sujets
                .iter()
                .filter(|sujet| self.groupe(sujet) == etat)
                .collect();
            if sujets.is_empty() {
                continue;
            }
            groupes.push(
                SectionLabel::new(format!("liste.{etat:?}"), etat.titre())
                    .trailing(
                        div()
                            .text_color(couleurs.text_tertiary)
                            .child(sujets.len().to_string()),
                    )
                    .into_any_element(),
            );
            for sujet in sujets {
                groupes.push(self.ligne(sujet, etat, maintenant, cx));
            }
        }
        div()
            .w(LARGEUR)
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(couleurs.sidebar_tint)
            .border_r_1()
            .border_color(couleurs.hairline())
            .child(
                div()
                    .h(entete::HAUTEUR)
                    .flex_none()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .px(space::XL)
                            .deplace()
                            .text_size(text::TITLE.0)
                            .line_height(text::TITLE.1)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Calque"),
                    )
                    .child(
                        IconButton::new(
                            "liste.dossier",
                            IconName::FolderOpen,
                            "Ouvrir le dossier des livrables",
                        )
                        .on_click(cx.listener(|this, _, _, cx| cx.open_with_system(&this.racine)))
                        .dans_l_entete(),
                    )
                    .child(vide(space::MD)),
            )
            .child(
                div()
                    .id("liste")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(space::SM)
                    .pb(space::LG)
                    .flex()
                    .flex_col()
                    .gap(space::ROW_GAP)
                    .children(groupes)
                    .when(biblio.sujets.is_empty(), |liste| {
                        liste.child(
                            div()
                                .px(space::MD)
                                .py(space::LG)
                                .text_color(couleurs.text_secondary)
                                .child("Aucun livrable pour l'instant."),
                        )
                    }),
            )
            .child(self.ligne_du_mode_d_emploi(cx))
            .child(self.pied_de_liste(cx))
            .into_any_element()
    }

    /// Le groupe d'un sujet. Celui où l'on écrit reste à sa place jusqu'à ce qu'on le quitte.
    fn groupe(&self, sujet: &Sujet) -> Etat {
        match &self.groupe_garde {
            Some((cle, etat)) if *cle == sujet.cle => *etat,
            _ => sujet.etat(),
        }
    }

    fn ligne(
        &self,
        sujet: &Sujet,
        etat: Etat,
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        // Les fils dont on voit le travail, dans l'ordre des vues.
        let mut fils: Vec<&str> = Vec::new();
        for vue in sujet.vues(None) {
            let fil = vue.depot.depot.fil.as_str();
            if !fils.contains(&fil) {
                fils.push(fil);
            }
        }
        if fils.is_empty() {
            fils.extend(sujet.depots.first().map(|depot| depot.depot.fil.as_str()));
        }
        let detail = fils.join(", ");
        let joue = self
            .jeu
            .as_ref()
            .is_some_and(|jeu| jeu.cible.sujet == sujet.cle);
        let cle = sujet.cle.clone();
        ListRow::new(format!("liste.sujet.{}", sujet.cle), sujet.nom.clone())
            .icon(sujet.genre().map_or(IconName::File, |genre| genre.icone()))
            .second_line(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .min_w_0()
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.text_secondary)
                    // Son niveau est ouvert, même quand on regarde autre chose.
                    .when(joue, |ligne| {
                        ligne.child(
                            div()
                                .flex_none()
                                .size(dot::MEDIUM)
                                .rounded(radius::PILL)
                                .bg(couleurs.hue(Status::Success).solid),
                        )
                    })
                    .child(div().flex_1().min_w_0().truncate().child(detail)),
            )
            .trailing(temps::court(sujet.date(), maintenant))
            .unread(etat == Etat::AVoir)
            .selected(
                self.mode_d_emploi.is_none() && self.ouvert.as_deref() == Some(sujet.cle.as_str()),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.ouvrir_sujet(&cle, cx)))
            .into_any_element()
    }

    /// Toujours là, sous les sujets. Un second clic revient à ce qu'on regardait.
    fn ligne_du_mode_d_emploi(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex_none()
            .px(space::SM)
            .pb(space::SM)
            .child(
                ListRow::new("liste.mode-d-emploi", "Mode d'emploi")
                    .icon(IconName::BookOpen)
                    .selected(self.mode_d_emploi.is_some())
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.mode_d_emploi.is_some() {
                            this.fermer_le_mode_d_emploi(cx);
                        } else {
                            this.ouvrir_le_mode_d_emploi(Chapitre::default(), cx);
                        }
                    })),
            )
            .into_any_element()
    }

    fn pied_de_liste(&self, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        let choix = reglages::lus(cx).couleurs;
        let bouton = |couleurs: Couleurs, icone: IconName, nom: &'static str| {
            IconButton::new(format!("couleurs.{nom}"), icone, nom)
                .size(ui::ControlSize::Small)
                .selected(choix == couleurs)
                .on_click(cx.listener(move |_, _, _, cx| apparence::choisir(couleurs, cx)))
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(space::HAIR)
            .px(space::LG)
            .py(space::MD)
            .border_t_1()
            .border_color(couleurs.hairline())
            .child(bouton(
                Couleurs::Systeme,
                IconName::Monitor,
                "Comme Windows",
            ))
            .child(bouton(Couleurs::Clair, IconName::Sun, "Clair"))
            .child(bouton(Couleurs::Sombre, IconName::Moon, "Sombre"))
            .child(div().flex_1())
            .child(if self.nouvelle_version.is_some() {
                Button::new("version.nouvelle", "Nouvelle version")
                    .size(ControlSize::Small)
                    .icon(IconName::RotateCcw)
                    .on_click(cx.listener(|this, _, _, cx| this.passer_la_releve(cx)))
                    .into_any_element()
            } else {
                div()
                    .text_size(text::MICRO.0)
                    .line_height(text::MICRO.1)
                    .text_color(couleurs.text_tertiary)
                    .child(concat!("version ", env!("CARGO_PKG_VERSION")))
                    .into_any_element()
            })
            .into_any_element()
    }
}
