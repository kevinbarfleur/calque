//! Ce qu'on répond dans les pages.
//!
//! Un document fait avec le style de Calque (`document`) pose des questions. À chaque geste, la page dit
//! tout ce qu'on lui a répondu : Calque le garde dans la note de sa vue, mot pour mot, et le montre dans la
//! colonne de droite. Une page qui s'ouvre demande ce qu'on lui avait répondu.

use super::Fenetre;
use super::note::Place;
use crate::bibliotheque::{DepotLu, Sujet, VueMontree};
use crate::depot::Genre;
use crate::retours::{Bloc, Reponse};
use crate::web::{Cible, Dit, Parole};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use ui::tokens::{radius, space, text};
use ui::{ActiveTheme as _, ControlSize, IconButton, IconName};

/// Au-delà, une longue réponse est coupée dans la colonne. La note la garde entière.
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

/// Remplace tout ce qui était répondu dans une page. Les réponses suivent l'ordre des pages ; une page
/// ouverte depuis une autre n'a pas de bouton : elle vient après.
fn repondre(
    toutes: &mut Vec<Reponse>,
    page: &str,
    reponses: impl Iterator<Item = Reponse>,
    pages: &[(String, String)],
) {
    toutes.retain(|dite| dite.page != page);
    toutes.extend(reponses);
    let rang = |fichier: &str| pages.iter().position(|(autre, _)| autre == fichier);
    toutes.sort_by_key(|dite| rang(&dite.page).unwrap_or(usize::MAX));
}

/// Les pages d'un dépôt, dans l'ordre de leurs boutons : le fichier de chacune, et son nom s'il y en a
/// plusieurs.
pub(super) fn pages(depot: &DepotLu) -> Vec<(String, String)> {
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

/// Ce qu'on a répondu dans une page.
fn repondu<'a>(sujet: &'a Sujet, depot: &DepotLu, page: &str) -> Vec<&'a Reponse> {
    (sujet.note(&depot.cle, Genre::Page).into_iter())
        .flat_map(|note| &note.reponses)
        .filter(|dite| dite.page == page)
        .collect()
}

impl Fenetre {
    /// Une page a parlé : elle demande ce qu'on lui avait répondu, ou dit ce qu'on vient d'y répondre.
    /// Elle reçoit la même chose en retour, et sait alors que c'est noté.
    pub(super) fn entendre(&mut self, parole: Parole, window: &mut Window, cx: &mut Context<Self>) {
        let biblio = self.biblio.clone();
        let Some((sujet, depot)) = biblio.depot(&parole.dossier) else {
            return;
        };
        let page = parole.page;
        self.page_ouverte = Some((parole.dossier, page.clone()));
        let place = Place {
            sujet: sujet.cle.clone(),
            depot: depot.cle.clone(),
            vue: Genre::Page,
        };
        let pages = pages(depot);
        let titre = (pages.iter())
            .find(|(autre, _)| *autre == page)
            .map_or(String::new(), |(_, titre)| titre.clone());
        let elle_s_ouvre = matches!(parole.dit, Dit::Lire);
        match parole.dit {
            Dit::Lire => {}
            Dit::Reponses { reponses } => {
                let reponses = (reponses.into_iter())
                    .filter(|dite| !dite.reponse.trim().is_empty())
                    .map(|dite| Reponse {
                        page: page.clone(),
                        titre: titre.clone(),
                        ..dite
                    });
                self.message = None;
                self.changer_la_note(
                    &place,
                    |note| repondre(&mut note.reponses, &page, reponses, &pages),
                    cx,
                );
            }
            Dit::Annoter { bloc } => {
                let bloc = Bloc {
                    page,
                    titre,
                    ..bloc
                };
                self.annoter(place, bloc, window, cx);
            }
        }
        self.rappeler_a_la_page();
        if elle_s_ouvre {
            self.viser_si_c_est_elle();
        }
    }

    /// Dit à la page ouverte ce qu'on lui a répondu, même cachée. Elle sait alors que c'est noté.
    pub(super) fn rappeler_a_la_page(&self) {
        if let Some((dossier, page)) = &self.page_ouverte
            && let Some((sujet, depot)) = self.biblio.depot(dossier)
            && let Some(web) = &self.web
        {
            web.rappeler(&depot.dossier, page, &repondu(sujet, depot, page));
            let place = Place {
                sujet: sujet.cle.clone(),
                depot: depot.cle.clone(),
                vue: Genre::Page,
            };
            self.numeroter_la_page(&place, &depot.dossier, page);
        }
    }

    fn retirer_une_reponse(&mut self, rang: usize, cx: &mut Context<Self>) {
        let Some((place, _)) = self.dans_le_champ.clone() else {
            return;
        };
        self.changer_la_note(
            &place,
            |note| {
                if rang < note.reponses.len() {
                    note.reponses.remove(rang);
                }
            },
            cx,
        );
        self.rappeler_a_la_page();
    }

    /// Ce qu'on a répondu dans les pages, au-dessus de ce qu'on écrit.
    pub(super) fn tes_reponses(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let reponses = &self.note_montree()?.reponses;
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
                        format!("Remove your answer: {}", dite.question),
                    )
                    .size(ControlSize::Small)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.retirer_une_reponse(rang, cx);
                    }));
                    let (page, question) = (dite.page.clone(), dite.question.clone());
                    div()
                        .id(SharedString::from(format!("reponse.{rang}")))
                        .role(Role::Button)
                        .aria_label(format!("Go to the question: {question}"))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let cible = Cible::Question(question.clone());
                            this.montrer_dans_la_page(&page, cible, cx);
                        }))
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
            bloc.child(discret().child(format!("and {reste} more")))
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bibliotheque;
    use crate::retours::Retour;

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
        let textes = |page: &str| {
            let biblio = lire();
            let (sujet, depot) = biblio.depot(&depot).unwrap();
            let reponses = repondu(sujet, depot, page);
            let reponses = reponses.iter().map(|dite| dite.reponse.clone());
            reponses.collect::<Vec<_>>().join(", ")
        };
        assert_eq!(textes("a.html"), "");
        let ordre = pages(lire().depot(&depot).unwrap().1);
        let mut note = Retour::nouveau("2026-12-24-2000-regles", "Règles", Genre::Page);
        let mut dire = |page: &str, reponses: Vec<Reponse>| {
            repondre(&mut note.reponses, page, reponses.into_iter(), &ordre);
            note.enregistrer(&ici, crate::temps::lire("2026-12-24T21:00:00Z").unwrap())
                .unwrap();
            let ordre = note.reponses.iter().map(|dite| dite.page.as_str());
            ordre.collect::<Vec<_>>().join(" ")
        };
        // Chaque page garde ses réponses, dans l'ordre des boutons.
        dire("b.html", vec![dite("b.html", "Le bruit", "Non")]);
        let page = "a.html";
        let ordre = dire(page, vec![dite(page, "Quel camp ?", "Les archers")]);
        assert_eq!(ordre, "a.html b.html");
        dire(page, vec![dite(page, "Quel camp ?", "Le géant")]);
        assert_eq!(
            (textes(page).as_str(), textes("b.html").as_str()),
            ("Le géant", "Non")
        );
        // Tout effacer dans une page ne touche pas à l'autre.
        dire(page, Vec::new());
        assert_eq!(
            (textes(page).as_str(), textes("b.html").as_str()),
            ("", "Non")
        );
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
