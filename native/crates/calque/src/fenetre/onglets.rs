//! Les quatre façons de parcourir la liste : l'accueil et tout ce qu'il y a, ce qui se lance, ce qui attend
//! une réponse, et les notes qu'on a laissées. Un sélecteur sans mots, au-dessus de la liste.

use super::EnChangement as _;
use super::Fenetre;
use super::rayons::{avec_ses_nouveaux, compte};
use crate::bibliotheque::{Bibliotheque, Sujet};
use crate::chantiers::{Ligne, garder};
use crate::rayons::RayonMontre;
use crate::sortes::Sorte;
use gpui_kit::{
    AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div,
};
use ui::tokens::{space, text};
use ui::{ActiveTheme as _, IconName, Segment, Segmented};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Onglet {
    #[default]
    Accueil,
    Jouer,
    Repondre,
    Notes,
}

impl Onglet {
    const TOUS: [Self; 4] = [Self::Accueil, Self::Jouer, Self::Repondre, Self::Notes];

    fn cle(self) -> &'static str {
        match self {
            Self::Accueil => "accueil",
            Self::Jouer => "jouer",
            Self::Repondre => "repondre",
            Self::Notes => "notes",
        }
    }

    fn nom(self) -> &'static str {
        match self {
            Self::Accueil => "Home",
            Self::Jouer => "To play",
            Self::Repondre => "To answer",
            Self::Notes => "Notes",
        }
    }

    fn icone(self) -> IconName {
        match self {
            Self::Accueil => IconName::House,
            Self::Jouer => IconName::Gamepad2,
            Self::Repondre => IconName::MessageCircleQuestionMark,
            Self::Notes => IconName::MessageSquareText,
        }
    }

    /// Ce que la liste montre, en tête, et ce qu'elle dit quand il n'y a rien.
    fn titre(self, vide: bool) -> &'static str {
        match (self, vide) {
            (Self::Accueil, _) => "",
            (Self::Jouer, false) => "What can be played",
            (Self::Jouer, true) => "Nothing to play yet.",
            (Self::Repondre, false) => "Waiting for your answer",
            (Self::Repondre, true) => "No question is waiting for you.",
            (Self::Notes, false) => "Your notes",
            (Self::Notes, true) => "You have not written a note yet.",
        }
    }

    fn garde(self, sujet: &Sujet) -> bool {
        match self {
            Self::Accueil => true,
            Self::Jouer => sujet.sorte() == Sorte::Jeu,
            Self::Repondre => sujet.page_sans_reponse(),
            Self::Notes => sujet.retours.iter().any(|note| note.dit_quelque_chose()),
        }
    }
}

/// Ce que la liste garde, selon l'onglet choisi.
pub(super) struct Gardee<'a> {
    pub libres: Vec<Ligne<'a>>,
    pub rayons: Vec<RayonMontre<'a>>,
    pub rangee: bool,
    pub filtree: bool,
}

impl Fenetre {
    /// Ce que la liste montre en ce moment. Les archives n'ont leur place que dans la liste entière. Le
    /// sujet qu'on y a ouvert y reste : répondre à une question ne le retire pas de sous la souris.
    pub(super) fn liste_montre(&self, biblio: &Bibliotheque, sujet: &Sujet) -> bool {
        self.onglet == Onglet::Accueil
            || self.tenu_dans_l_onglet.as_ref() == Some(&sujet.cle)
            || (self.onglet.garde(sujet) && !biblio.est_archive(sujet))
    }

    /// Ce qui n'a pas de dossier, puis les dossiers, avec seulement ce que la liste montre : un chantier n'y
    /// garde que les siens. `rangee` : la liste a au moins un dossier ou un chantier. `filtree` : on ne voit
    /// pas tout.
    pub(super) fn ce_que_garde_la_liste<'a>(&self, biblio: &'a Bibliotheque) -> Gardee<'a> {
        let (mut libres, mut rayons) = (biblio.sans_rayon(), biblio.rayons());
        let rangee = !rayons.is_empty() || libres.iter().any(|ligne| ligne.chantier.is_some());
        let filtree = self.onglet != Onglet::Accueil;
        if filtree {
            garder(&mut libres, |sujet| self.liste_montre(biblio, sujet));
            for rayon in &mut rayons {
                garder(&mut rayon.lignes, |sujet| self.liste_montre(biblio, sujet));
            }
            rayons.retain(|rayon| !rayon.lignes.is_empty());
        }
        Gardee {
            libres,
            rayons,
            rangee,
            filtree,
        }
    }

    pub(super) fn choisir_l_onglet(&mut self, onglet: Onglet, cx: &mut Context<Self>) {
        self.onglet = onglet;
        self.tenu_dans_l_onglet = None;
        if onglet == Onglet::Accueil {
            self.aller_a_l_accueil(cx);
        }
        cx.notify();
    }

    /// Un sujet s'ouvre : il garde sa place dans la liste qu'on parcourt.
    pub(super) fn tenir_dans_l_onglet(&mut self, cle: &str) {
        let biblio = self.biblio.clone();
        self.tenu_dans_l_onglet = (biblio.sujet(cle))
            .filter(|sujet| self.onglet != Onglet::Accueil && self.liste_montre(&biblio, sujet))
            .map(|sujet| sujet.cle.clone());
    }

    pub(super) fn onglets(&self, biblio: &Bibliotheque, cx: &mut Context<Self>) -> AnyElement {
        let sujets: Vec<&Sujet> = biblio.sujets.iter().collect();
        let nouveaux = self.combien_de_nouveaux(&sujets, cx);
        let en_attente = (sujets.iter())
            .filter(|sujet| Onglet::Repondre.garde(sujet))
            .filter(|sujet| !biblio.est_archive(sujet))
            .count();
        let choisi = Onglet::TOUS
            .iter()
            .position(|onglet| *onglet == self.onglet);
        let segments = Onglet::TOUS.map(|onglet| {
            let (nom, signale) = match onglet {
                Onglet::Accueil => (avec_ses_nouveaux(onglet.nom(), nouveaux), nouveaux > 0),
                Onglet::Repondre if en_attente > 0 => {
                    (format!("{}: {en_attente}", onglet.nom()), true)
                }
                _ => (onglet.nom().to_string(), false),
            };
            Segment::new(onglet.cle(), nom)
                .icon(onglet.icone())
                .dot(signale && onglet != self.onglet)
        });
        div()
            .flex_none()
            .px(space::LG)
            .pb(space::MD)
            .child(
                Segmented::new("onglets", "Show", segments)
                    .icons_only(true)
                    .stretch(true)
                    // Un second clic sur la maison ramène à l'accueil.
                    .reselect(true)
                    .selection(choisi)
                    .on_change(
                        cx.listener(|this, rang: &usize, _, cx| {
                            this.choisir_l_onglet(Onglet::TOUS[*rang], cx);
                        })
                        .into_change(),
                    ),
            )
            .into_any_element()
    }

    /// Une ligne discrète, au-dessus d'une liste qui ne montre pas tout.
    pub(super) fn ce_que_montre_la_liste(
        &self,
        biblio: &Bibliotheque,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        if self.onglet == Onglet::Accueil || biblio.sujets.is_empty() {
            return None;
        }
        let couleurs = cx.theme().colors;
        let combien = (biblio.sujets.iter())
            .filter(|sujet| self.liste_montre(biblio, sujet))
            .count();
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .px(space::MD)
                .pb(space::SM)
                .text_size(text::SMALL.0)
                .line_height(text::SMALL.1)
                .text_color(couleurs.text_secondary)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM)
                        .child(self.onglet.titre(combien == 0)),
                )
                .children((combien > 0).then(|| compte(combien, &couleurs)))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bibliotheque;
    use crate::depot::Genre;
    use crate::retours::{Avis, Retour};
    use jiff::Timestamp;

    #[test]
    fn une_question_attend_jusqu_a_ce_qu_on_reponde() {
        let racine = tempfile::tempdir().unwrap();
        let livrer = |cle: &str, regarder: &str, vues: &str| {
            let depot = racine.path().join(cle).join("2026-12-24-2000-agent");
            std::fs::create_dir_all(&depot).unwrap();
            let json = format!(
                r#"{{ "sujet": "{cle}", "fil": "Agent", "date": "2026-12-24T20:00:00Z",
                    "a_regarder": ["{regarder}"], "vues": [{vues}] }}"#
            );
            std::fs::write(depot.join("depot.json"), json).unwrap();
            std::fs::write(depot.join("a.html"), r#"<div class="trancher">"#).unwrap();
        };
        let page = r#"{ "vue": "page", "fichier": "a.html" }"#;
        let fiche = r##"{ "vue": "fiche", "texte": "# Lire" }"##;
        let jeu = r#"{ "vue": "jouer", "programme": "jeu.exe" }"#;
        livrer("page", "Le tableau.", page);
        // Ce qu'un agent demande en passant n'est pas une question à trancher : il y en aurait partout.
        livrer("rythme", "Est-ce trop long ?", fiche);
        livrer("texte", "Le premier paragraphe.", fiche);
        livrer("jeu", "Le combat.", &format!("{jeu}, {page}"));
        let dans = |onglet: Onglet| {
            let biblio = bibliotheque::lire(racine.path());
            let mut cles: Vec<String> = (biblio.sujets.iter())
                .filter(|sujet| onglet.garde(sujet))
                .map(|sujet| sujet.cle.clone())
                .collect();
            cles.sort();
            cles
        };
        // Un jeu peut aussi poser une question : il est dans les deux listes.
        assert_eq!(dans(Onglet::Jouer), ["jeu"]);
        assert_eq!(dans(Onglet::Repondre), ["jeu", "page"]);
        assert!(dans(Onglet::Notes).is_empty());
        let biblio = bibliotheque::lire(racine.path());
        let sujet = biblio.sujet("page").unwrap();
        let mut note = Retour::nouveau(&sujet.depots[0].cle, "Agent", Genre::Page);
        note.avis = Avis::Bon;
        note.enregistrer(&sujet.dossier, Timestamp::now()).unwrap();
        assert_eq!(dans(Onglet::Repondre), ["jeu"]);
        assert!(
            dans(Onglet::Notes).is_empty(),
            "« All good » n'est pas une note"
        );
        note.ecrire_le_texte("Un peu long.", None);
        note.enregistrer(&sujet.dossier, Timestamp::now()).unwrap();
        assert_eq!(dans(Onglet::Notes), ["page"]);
    }
}
