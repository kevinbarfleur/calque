//! Ce qu'on répond dans les pages.
//!
//! Un document fait avec le style de Calque (`document`) pose des questions. À chaque geste, la page dit
//! tout ce qu'on lui a répondu : Calque le garde avec l'avis commencé, le montre dans la colonne de
//! droite, et l'envoie avec lui, mot pour mot. Une page qui s'ouvre demande ce qu'on lui avait répondu :
//! c'est dans l'avis commencé, ou dans le dernier envoyé.

use super::avis::cle_du_brouillon;
use super::{Brouillon, Fenetre};
use crate::bibliotheque::{DepotLu, Sujet, VueMontree};
use crate::brouillons;
use crate::depot::Genre;
use crate::retours::Reponse;
use crate::web::{Dit, Parole};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, Window, div};
use ui::tokens::{radius, space, text};
use ui::{ActiveTheme as _, ControlSize, IconButton, IconName};

/// Au-delà, une longue réponse est coupée dans la colonne. Elle part entière.
const LIGNES: usize = 6;

/// Les lignes d'une réponse à montrer, et combien il en reste.
fn debut(reponse: &str) -> (Vec<&str>, usize) {
    let mut lignes: Vec<&str> = reponse.lines().collect();
    let reste = if lignes.len() > LIGNES {
        lignes.split_off(LIGNES - 1).len()
    } else {
        0
    };
    (lignes, reste)
}

impl Brouillon {
    /// Remplace tout ce qui était répondu dans une page.
    fn repondre(&mut self, page: &str, reponses: Vec<Reponse>) {
        self.reponses.retain(|dite| dite.page != page);
        self.reponses.extend(reponses);
        self.touchees.insert(page.to_string());
    }
}

/// Les pages d'un dépôt, dans l'ordre de leurs boutons : le fichier de chacune, et son nom s'il y en a
/// plusieurs.
fn pages(depot: &DepotLu) -> Vec<(String, String)> {
    let Some(vue) = depot.depot.vues.iter().find(|vue| vue.genre == Genre::Page) else {
        return Vec::new();
    };
    let vue = VueMontree {
        genre: vue.genre,
        depot,
        elements: &vue.elements,
    };
    let seule = vue.elements.len() == 1;
    vue.elements
        .iter()
        .enumerate()
        .map(|(rang, element)| {
            let fichier = element.fichier.as_deref().unwrap_or_default();
            let nom = if seule {
                String::new()
            } else {
                vue.nom_de_l_element(rang)
            };
            (fichier.replace('\\', "/"), nom)
        })
        .collect()
}

/// Ce qu'on a répondu dans une page, et si c'est déjà parti avec un avis.
fn repondu<'a>(
    brouillon: Option<&'a Brouillon>,
    sujet: &'a Sujet,
    depot: &DepotLu,
    page: &str,
) -> (Vec<&'a Reponse>, bool) {
    let dans = |reponses: &'a [Reponse]| -> Vec<&'a Reponse> {
        reponses.iter().filter(|dite| dite.page == page).collect()
    };
    if let Some(brouillon) = brouillon.filter(|avis| avis.touchees.contains(page)) {
        return (dans(&brouillon.reponses), false);
    }
    sujet
        .retours
        .iter()
        .filter(|retour| retour.depot == depot.cle)
        .map(|retour| dans(&retour.reponses))
        .find(|reponses| !reponses.is_empty())
        .map_or((Vec::new(), false), |reponses| (reponses, true))
}

impl Fenetre {
    /// Une page a parlé : elle demande ce qu'on lui avait répondu, ou dit ce qu'on vient d'y répondre.
    /// Elle reçoit la même chose en retour, et sait alors que c'est noté.
    pub(super) fn entendre(&mut self, parole: Parole, _: &mut Window, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        let Some((sujet, depot)) = biblio.depot(&parole.dossier) else {
            return;
        };
        let page = parole.page;
        self.page_ouverte = Some((parole.dossier, page.clone()));
        if let Dit::Reponses { reponses } = parole.dit {
            let pages = pages(depot);
            let rang = |fichier: &str| pages.iter().position(|(autre, _)| autre == fichier);
            let titre = rang(&page).map_or("", |rang| pages[rang].1.as_str());
            let reponses = reponses
                .into_iter()
                .filter(|dite| !dite.reponse.trim().is_empty())
                .map(|dite| Reponse {
                    page: page.clone(),
                    titre: titre.to_string(),
                    ..dite
                })
                .collect();
            let cle = cle_du_brouillon(sujet, depot);
            let brouillon = self.brouillons.entry(cle.clone()).or_default();
            brouillon.repondre(&page, reponses);
            // Une page ouverte depuis une autre n'a pas de bouton : elle vient après.
            brouillon
                .reponses
                .sort_by_key(|dite| rang(&dite.page).unwrap_or(usize::MAX));
            self.garder_les_reponses(&cle);
            self.message = None;
            cx.notify();
        }
        self.rappeler(sujet, depot, &page);
    }

    /// Écrit tout de suite les réponses d'un avis commencé.
    fn garder_les_reponses(&self, cle: &str) {
        let reponses = self
            .brouillons
            .get(cle)
            .map_or(&[][..], |brouillon| &brouillon.reponses);
        if let Err(erreur) = brouillons::ecrire_les_reponses(&brouillons::racine(), cle, reponses) {
            log::warn!("les réponses n'ont pas pu être gardées : {erreur}");
        }
    }

    fn rappeler(&self, sujet: &Sujet, depot: &DepotLu, page: &str) {
        let brouillon = self.brouillons.get(&cle_du_brouillon(sujet, depot));
        let (reponses, parties) = repondu(brouillon, sujet, depot, page);
        if let Some(web) = &self.web {
            web.rappeler(&depot.dossier, page, &reponses, parties);
        }
    }

    /// Dit à la page ouverte ce qu'on lui a répondu : ça vient de changer dans Calque, pas chez elle. Elle
    /// l'apprend même cachée, quand l'avis part pendant qu'on joue.
    pub(super) fn rappeler_a_la_page(&self) {
        let biblio = self.biblio.clone();
        if let Some((dossier, page)) = &self.page_ouverte
            && let Some((sujet, depot)) = biblio.depot(dossier)
        {
            self.rappeler(sujet, depot, page);
        }
    }

    fn retirer_une_reponse(&mut self, rang: usize, cx: &mut Context<Self>) {
        let Some(cle) = self.brouillon_montre.clone() else {
            return;
        };
        let Some(brouillon) = self.brouillons.get_mut(&cle) else {
            return;
        };
        if rang < brouillon.reponses.len() {
            brouillon.reponses.remove(rang);
            self.garder_les_reponses(&cle);
            self.rappeler_a_la_page();
            cx.notify();
        }
    }

    /// Ce qui partira avec l'avis, au-dessus de ce qu'on écrit.
    pub(super) fn tes_reponses(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let reponses = &self.brouillon()?.reponses;
        if reponses.is_empty() {
            return None;
        }
        let couleurs = cx.theme().colors;
        Some(
            div()
                .p(space::LG)
                .rounded(radius::CARD)
                .bg(couleurs.wash(0.05))
                .flex()
                .flex_col()
                .gap(space::LG)
                .children(reponses.iter().enumerate().map(|(rang, dite)| {
                    let retirer = IconButton::new(
                        format!("reponse.{rang}.retirer"),
                        IconName::X,
                        format!("Retirer ta réponse : {}", dite.question),
                    )
                    .size(ControlSize::Small)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.retirer_une_reponse(rang, cx)),
                    );
                    div()
                        .flex()
                        .items_start()
                        .gap(space::SM)
                        .child(div().flex_1().min_w_0().child(une_reponse(dite, cx)))
                        // À la hauteur de la question, même si le bouton est plus grand qu'elle.
                        .child(
                            div()
                                .flex_none()
                                .h(text::SMALL.1)
                                .flex()
                                .items_center()
                                .child(retirer),
                        )
                }))
                .into_any_element(),
        )
    }
}

/// La question en petit, et la réponse dessous.
pub(super) fn une_reponse(dite: &Reponse, cx: &Context<Fenetre>) -> AnyElement {
    let discret = || {
        div()
            .text_size(text::SMALL.0)
            .line_height(text::SMALL.1)
            .text_color(cx.theme().colors.text_secondary)
    };
    let (lignes, reste) = debut(&dite.reponse);
    // Un texte écrit d'un trait a droit à toute la place ; dans une liste, chaque ligne reste courte.
    let hauteur = if lignes.len() == 1 { LIGNES } else { 2 };
    div()
        .flex()
        .flex_col()
        .gap(space::HAIR)
        .child(discret().child(dite.intitule()))
        .child(
            div().children(
                lignes
                    .iter()
                    .map(|ligne| div().line_clamp(hauteur).child(ligne.to_string())),
            ),
        )
        .when(reste > 0, |bloc| {
            bloc.child(discret().child(format!("et {reste} autres")))
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bibliotheque;
    use crate::retours::{self, Avis, Nouveau};

    fn dite(page: &str, question: &str, reponse: &str) -> Reponse {
        Reponse {
            question: question.into(),
            reponse: reponse.into(),
            page: page.into(),
            titre: String::new(),
        }
    }

    #[test]
    fn une_longue_reponse_se_coupe_dans_la_colonne() {
        let ecrire = |combien: usize| {
            let lignes: Vec<_> = (1..=combien).map(|rang| rang.to_string()).collect();
            lignes.join("\n")
        };
        assert_eq!(debut("Oui"), (vec!["Oui"], 0));
        assert_eq!(debut(&ecrire(6)).0.len(), 6);
        // Jamais « et 1 autres » : la ligne de trop aurait pris la même place.
        assert_eq!(debut(&ecrire(7)), (vec!["1", "2", "3", "4", "5"], 2));
        assert_eq!(debut(&ecrire(271)).1, 266);
    }

    #[test]
    fn une_page_retrouve_ce_qu_on_lui_a_repondu() {
        let racine = tempfile::tempdir().unwrap();
        let ici = racine.path().join("combats");
        let depot = ici.join("2026-12-24-2000-regles");
        std::fs::create_dir_all(&depot).unwrap();
        for page in ["a.html", "b.html"] {
            std::fs::write(depot.join(page), "").unwrap();
        }
        std::fs::write(
            depot.join("depot.json"),
            r#"{ "sujet": "Les combats", "fil": "Règles", "vues": [ { "vue": "page", "elements": [
                { "titre": "Le bilan", "fichier": "a.html" }, { "fichier": "b.html" } ] } ] }"#,
        )
        .unwrap();
        let lire = || bibliotheque::lire(racine.path());
        let envoyer = |reponses: &[Reponse], quand: &str| {
            let nouveau = Nouveau {
                depot: "2026-12-24-2000-regles".into(),
                fil: "Règles".into(),
                avis: Avis::AReprendre,
                texte: String::new(),
                reponses: reponses.to_vec(),
                vue: Some(Genre::Page),
                photos: Vec::new(),
                ou: None,
                images_par_seconde: None,
                journal: None,
            };
            retours::enregistrer(&ici, &nouveau, crate::temps::lire(quand).unwrap()).unwrap();
        };
        let textes = |brouillon: Option<&Brouillon>, page: &str| {
            let biblio = lire();
            let (sujet, depot) = biblio.depot(&depot).unwrap();
            let (reponses, parties) = repondu(brouillon, sujet, depot, page);
            let reponses = reponses.iter().map(|dite| dite.reponse.clone());
            (reponses.collect::<Vec<_>>().join(", "), parties)
        };
        assert_eq!(textes(None, "a.html"), (String::new(), false));
        // Le dernier avis qui a répondu à cette page compte, même s'il y en a eu un autre depuis.
        envoyer(
            &[dite("a.html", "Quel camp ?", "Les archers")],
            "2026-12-24T21:00:00Z",
        );
        envoyer(
            &[dite("a.html", "Quel camp ?", "Le géant")],
            "2026-12-24T21:10:00Z",
        );
        envoyer(&[dite("b.html", "Le bruit", "Non")], "2026-12-24T21:20:00Z");
        assert_eq!(textes(None, "a.html"), ("Le géant".into(), true));
        assert_eq!(textes(None, "b.html"), ("Non".into(), true));
        // Une réponse pas encore partie passe devant, page par page.
        let mut brouillon = Brouillon::default();
        assert!(brouillon.est_vide());
        brouillon.repondre("a.html", vec![dite("a.html", "Quel camp ?", "Aucun")]);
        assert!(!brouillon.est_vide());
        assert_eq!(textes(Some(&brouillon), "a.html"), ("Aucun".into(), false));
        assert_eq!(textes(Some(&brouillon), "b.html"), ("Non".into(), true));
        // Tout effacer dans la page ne fait pas revenir ce qui était parti.
        brouillon.repondre("a.html", Vec::new());
        assert!(brouillon.est_vide());
        assert_eq!(textes(Some(&brouillon), "a.html"), (String::new(), false));
        // Chaque page a un nom quand il y en a plusieurs.
        let biblio = lire();
        let noms = pages(biblio.depot(&depot).unwrap().1);
        let attendu = [("a.html", "Le bilan"), ("b.html", "Page 2")];
        assert_eq!(
            noms,
            attendu.map(|(page, nom)| (page.to_string(), nom.to_string()))
        );
    }
}
