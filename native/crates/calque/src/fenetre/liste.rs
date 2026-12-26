//! La colonne de gauche : les sujets. Sans dossier, ils sont groupés par ce qui presse ; dès qu'il y en a un,
//! par dossier (`rayons`).

use super::entete::{DansLEntete as _, Deplace as _, vide};
use super::mode_d_emploi::Chapitre;
use super::rayons::{Nommage, SujetTenu, Vise};
use super::{Fenetre, entete};
use crate::apparence;
use crate::bibliotheque::{Bibliotheque, Etat, Sujet};
use crate::reglages::{self, Couleurs};
use crate::temps;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use jiff::Timestamp;
use ui::tokens::{dot, radius, space, text};
use ui::{
    ActiveTheme as _, Button, ControlSize, Glyph, IconButton, IconName, ListRow, SectionLabel,
    Status,
};

pub const LARGEUR: Pixels = px(280.);

impl Fenetre {
    pub(super) fn colonne_liste(
        &mut self,
        biblio: &Bibliotheque,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let maintenant = Timestamp::now();
        let rayons = biblio.rayons();
        let lignes = if rayons.is_empty() {
            self.liste_par_etat(biblio, maintenant, cx)
        } else {
            self.liste_rangee(biblio, &rayons, maintenant, window, cx)
        };
        let nouveau = matches!(self.nommage, Some(Nommage::Nouveau(_)));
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
                            "liste.nouveau-dossier",
                            IconName::FolderPlus,
                            "Nouveau dossier",
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.nommer(Nommage::Nouveau(None), window, cx);
                        }))
                        .dans_l_entete(),
                    )
                    .child(vide(space::MD)),
            )
            .children(self.rangement_rate.clone().map(|raison| {
                div()
                    .flex_none()
                    .px(space::XL)
                    .pb(space::MD)
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(couleurs.hue(Status::Danger).solid)
                    .child(raison)
            }))
            // Au-dessus de ce qui défile : on le voit où qu'on soit dans la liste.
            .when(nouveau, |colonne| {
                colonne.child(
                    div()
                        .flex_none()
                        .px(space::SM)
                        .pb(space::SM)
                        .child(self.champ_du_nom(cx)),
                )
            })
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
                    .children(lignes)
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
            .child(self.menu_de_la_liste(biblio, &rayons, cx))
            .into_any_element()
    }

    /// La liste tant qu'il n'y a aucun dossier.
    fn liste_par_etat(
        &self,
        biblio: &Bibliotheque,
        maintenant: Timestamp,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let couleurs = cx.theme().colors;
        let mut lignes = Vec::new();
        for etat in Etat::TOUS {
            let sujets: Vec<&Sujet> = (biblio.sujets.iter())
                .filter(|sujet| self.groupe(sujet) == etat)
                .collect();
            if sujets.is_empty() {
                continue;
            }
            lignes.push(
                SectionLabel::new(format!("liste.{etat:?}"), etat.titre())
                    .trailing(
                        div()
                            .text_color(couleurs.text_tertiary)
                            .child(sujets.len().to_string()),
                    )
                    .into_any_element(),
            );
            for sujet in sujets {
                lignes.push(self.ligne(sujet, false, maintenant, cx));
            }
        }
        lignes
    }

    /// Le groupe d'un sujet. Celui où l'on écrit reste à sa place jusqu'à ce qu'on le quitte.
    pub(super) fn groupe(&self, sujet: &Sujet) -> Etat {
        match &self.groupe_garde {
            Some((cle, etat)) if *cle == sujet.cle => *etat,
            _ => sujet.etat(),
        }
    }

    /// Un sujet. `rangee` : la liste a des dossiers. Il dit alors lui-même où il en est, et se prend à la
    /// souris.
    pub(super) fn ligne(
        &self,
        sujet: &Sujet,
        rangee: bool,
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
        let etat = (self.groupe(sujet), rangee);
        let marque = match etat {
            (Etat::Note, true) => Some((IconName::StickyNote, Status::Waiting)),
            (Etat::Bon, true) => Some((IconName::Check, Status::Success)),
            _ => None,
        };
        let cle = sujet.cle.clone();
        let id = SharedString::from(format!("liste.sujet.{cle}"));
        let icone = sujet.genre().map_or(IconName::File, |genre| genre.icone());
        let vise = Vise::Sujet(cle.clone());
        let ligne = ListRow::new(id.clone(), sujet.nom.clone())
            .icon(icone)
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
                    .children(
                        marque.map(|(icone, statut)| {
                            Glyph::MENU.icon(icone, couleurs.hue(statut).solid)
                        }),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(detail)),
            )
            .trailing(temps::court(sujet.date(), maintenant))
            .actions(self.bouton_du_menu(&id, &sujet.nom, vise.clone(), cx))
            .unread(self.est_nouveau(sujet, cx))
            .selected(
                self.mode_d_emploi.is_none() && self.ouvert.as_deref() == Some(sujet.cle.as_str()),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.ouvrir_sujet(&cle, cx)));
        let ligne = self.avec_menu(&id, vise, ligne, cx);
        if !rangee {
            return ligne;
        }
        let tenu = SujetTenu {
            cle: sujet.cle.clone(),
            nom: sujet.nom.clone().into(),
            icone,
        };
        div()
            .id(SharedString::from(format!("{id}.prise")))
            .on_drag(tenu, |tenu, prise, _, cx| tenu.etiquette(prise, cx))
            .child(ligne)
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
