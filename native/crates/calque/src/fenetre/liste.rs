//! La colonne de gauche : les sujets. Sans dossier, ils sont groupés par ce qui presse ; dès qu'il y en a un,
//! par dossier (`rayons`), sous ce qui bouge en ce moment (`maintenant`).

use super::entete::{DansLEntete as _, Deplace as _, vide};
use super::maintenant::titre_de_partie;
use super::mode_d_emploi::Chapitre;
use super::onglets::Gardee;
use super::rayons::{Nommage, Vise, compte, signe_de_la_ligne};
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
    ActiveTheme as _, Button, ControlSize, IconButton, IconName, ListRow, SectionLabel, Status,
};

/// Un nom de chantier y tient en entier, avec son nombre et son âge.
pub const LARGEUR: Pixels = px(320.);

impl Fenetre {
    pub(super) fn colonne_liste(
        &mut self,
        biblio: &Bibliotheque,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let couleurs = cx.theme().colors;
        let maintenant = Timestamp::now();
        let Gardee {
            libres,
            rayons,
            rangee,
            filtree,
        } = self.ce_que_garde_la_liste(biblio);
        let lignes = if rangee {
            self.liste_rangee(&libres, &rayons, filtree, maintenant, window, cx)
        } else {
            self.liste_par_etat(biblio, maintenant, cx)
        };
        // Ce qui bouge, puis tout. Une liste triée a déjà son propre titre.
        let en_haut = rangee && !filtree;
        let recents = en_haut
            .then(|| self.maintenant(biblio, maintenant, window, cx))
            .flatten();
        let nouveau = matches!(self.nommage, Some(Nommage::Nouveau(_)));
        div()
            .id("liste.colonne")
            // La souris sortie, ce qu'on vient d'ouvrir peut quitter « Now ».
            .on_hover(cx.listener(|_, dedans: &bool, _, cx| {
                if !dedans {
                    cx.notify();
                }
            }))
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
                    .child(vide(space::MD))
                    .child(
                        IconButton::new("volet.liste", IconName::PanelLeftClose, "Hide the list")
                            .on_click(cx.listener(|this, _, _, cx| this.basculer_la_liste(cx)))
                            .dans_l_entete(),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .items_center()
                            .px(space::MD)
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
                            "New folder",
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
            .when(!biblio.sujets.is_empty(), |colonne| {
                colonne.child(self.onglets(biblio, cx))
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
                    .children(self.ce_que_montre_la_liste(biblio, cx))
                    .children(recents)
                    .when(en_haut, |liste| {
                        liste.child(titre_de_partie("Everything", &couleurs))
                    })
                    .children(lignes)
                    .when(biblio.sujets.is_empty(), |liste| {
                        liste.child(
                            div()
                                .px(space::MD)
                                .py(space::LG)
                                .text_color(couleurs.text_secondary)
                                .child("No deliverables yet."),
                        )
                    }),
            )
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
                .filter(|sujet| self.groupe(sujet) == etat && self.liste_montre(biblio, sujet))
                .collect();
            if sujets.is_empty() {
                continue;
            }
            lignes.push(
                SectionLabel::new(format!("liste.{etat:?}"), etat.titre())
                    .trailing(compte(sujets.len(), &couleurs))
                    .into_any_element(),
            );
            for sujet in sujets {
                lignes.push(self.ligne(sujet, maintenant, cx));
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

    pub(super) fn est_choisi(&self, sujet: &Sujet) -> bool {
        self.mode_d_emploi.is_none() && self.ouvert.as_deref() == Some(sujet.cle.as_str())
    }

    /// Un sujet, dans une liste sans dossier.
    fn ligne(&self, sujet: &Sujet, maintenant: Timestamp, cx: &mut Context<Self>) -> AnyElement {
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
        let joue = (self.jeu.as_ref()).is_some_and(|jeu| jeu.cible.sujet == sujet.cle);
        let cle = sujet.cle.clone();
        let id = SharedString::from(format!("liste.sujet.{cle}"));
        let vise = Vise::Sujet(cle.clone());
        let ligne = ListRow::new(id.clone(), sujet.nom.clone())
            .leading(signe_de_la_ligne(
                sujet.sorte(),
                &id,
                self.est_nouveau(sujet, cx),
                &couleurs,
            ))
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
            .actions(self.bouton_du_menu(&id, &sujet.nom, vise.clone(), cx))
            .unread(self.est_nouveau(sujet, cx))
            .selected(self.est_choisi(sujet))
            .on_click(cx.listener(move |this, _, _, cx| this.ouvrir_sujet(&cle, cx)));
        self.avec_menu(&id, vise, ligne, cx)
    }

    /// Tout en bas, en retrait : la version, les couleurs et le mode d'emploi.
    fn pied_de_liste(&self, cx: &mut Context<Self>) -> AnyElement {
        let couleurs = cx.theme().colors;
        let (icone, nom, suivante) = match reglages::lus(cx).couleurs {
            Couleurs::Systeme => (
                IconName::SunMoon,
                "Colours: same as Windows",
                Couleurs::Clair,
            ),
            Couleurs::Clair => (IconName::Sun, "Colours: light", Couleurs::Sombre),
            Couleurs::Sombre => (IconName::Moon, "Colours: dark", Couleurs::Systeme),
        };
        let version = if self.nouvelle_version.is_some() {
            Button::new("version.nouvelle", "New version")
                .size(ControlSize::Small)
                .icon(IconName::RotateCcw)
                .on_click(cx.listener(|this, _, _, cx| this.passer_la_releve(cx)))
                .into_any_element()
        } else {
            div()
                .pl(space::MD)
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(couleurs.text_tertiary)
                .child(concat!("Calque ", env!("CARGO_PKG_VERSION")))
                .into_any_element()
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(space::HAIR)
            .px(space::MD)
            .py(space::SM)
            .border_t_1()
            .border_color(couleurs.hairline())
            .child(version)
            .child(div().flex_1())
            .child(
                IconButton::new("couleurs", icone, nom)
                    .size(ControlSize::Small)
                    .on_click(cx.listener(move |_, _, _, cx| apparence::choisir(suivante, cx))),
            )
            .child(
                IconButton::new("liste.mode-d-emploi", IconName::CircleQuestionMark, "Guide")
                    .size(ControlSize::Small)
                    .selected(self.mode_d_emploi.is_some())
                    // Un second clic revient à ce qu'on regardait.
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
}
