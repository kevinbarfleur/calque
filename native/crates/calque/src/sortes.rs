//! La sorte d'un livrable : un petit signe au trait fin, devant son nom, pour reconnaître d'un coup d'œil
//! ce qui se lance de ce qui se lit.
//!
//! Calque la trouve tout seul, d'après ce que le livrable contient : aucun agent n'a à la dire, ni ne peut
//! l'oublier. Une seule est en couleur, le jeu. Les autres se distinguent par leur forme, en gris, plus
//! discrètes que le nom : la liste ne crie pas.

use crate::bibliotheque::Sujet;
use crate::depot::Genre;
use crate::signes::Teinte;
use gpui_kit::{Hsla, Pixels, Styled as _, Svg, svg};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use ui::theme::{Colors, mix};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sorte {
    /// Il se lance : un niveau, un combat, le jeu entier.
    Jeu,
    /// Un document qui attend une réponse. Répondu, il redevient un document.
    Question,
    Document,
    Film,
    Son,
    /// Des dessins, une carte.
    Images,
}

impl Sorte {
    pub const TOUTES: [Self; 6] = [
        Self::Jeu,
        Self::Question,
        Self::Document,
        Self::Film,
        Self::Son,
        Self::Images,
    ];

    pub fn nom(self) -> &'static str {
        match self {
            Self::Jeu => "Game",
            Self::Question => "Question",
            Self::Document => "Document",
            Self::Film => "Film",
            Self::Son => "Sound",
            Self::Images => "Images",
        }
    }

    /// Ce qu'elle veut dire, pour le mode d'emploi.
    pub fn sens(self) -> &'static str {
        match self {
            Self::Jeu => "It can be launched: a level, a fight, the whole game.",
            Self::Question => "A document that waits for your answer.",
            Self::Document => "To read.",
            Self::Film => "To watch.",
            Self::Son => "To listen to.",
            Self::Images => "Drawings, or a map.",
        }
    }

    /// La couleur du signe. Seul le jeu en a une.
    pub fn encre(self, couleurs: &Colors) -> Hsla {
        match self {
            Self::Jeu => mix(Teinte::Vert.couleur(), couleurs.text, 0.4),
            _ => couleurs.text_tertiary.opacity(0.75),
        }
    }

    /// Le signe, dans la couleur de sa sorte.
    pub fn signe(self, cote: Pixels, couleurs: &Colors) -> Svg {
        self.trace(cote, self.encre(couleurs))
    }

    pub fn trace(self, cote: Pixels, encre: Hsla) -> Svg {
        svg()
            .size(cote)
            .flex_none()
            .text_color(encre)
            .data(&TRACES[self as usize])
    }
}

/// Nos dessins, sur une grille de 24, au trait de 1,5. La manette a un voile de sa propre couleur.
static TRACES: LazyLock<[Arc<[u8]>; 6]> = LazyLock::new(|| {
    [
        r#"<rect fill="currentColor" fill-opacity=".16" x="2.5" y="5.5" width="19" height="13" rx="6"/><path d="M6.7 12h3.6M8.5 10.2v3.6M15 13.3h.01M17.6 10.8h.01"/>"#,
        r#"<path d="M7.5 4h9A4.5 4.5 0 0 1 21 8.5v5a4.5 4.5 0 0 1-4.5 4.5H12l-4.3 3.2V18H7.5A4.5 4.5 0 0 1 3 13.5v-5A4.5 4.5 0 0 1 7.5 4z"/><path d="M10.1 9.1a2 2 0 1 1 2.9 1.8c-.6.3-1 .7-1 1.3M12 14.5h.01"/>"#,
        r#"<path d="M14 3H8a2.5 2.5 0 0 0-2.5 2.5v13A2.5 2.5 0 0 0 8 21h8a2.5 2.5 0 0 0 2.5-2.5V7.5z"/><path d="M9.2 12.5h5.6M9.2 16h3.6"/>"#,
        r#"<rect x="3" y="5" width="18" height="14" rx="3"/><path d="M10.3 9.5v5l4.2-2.5z"/>"#,
        r#"<path d="M4 10.5v3M8 7.5v9M12 4.5v15M16 8.5v7M20 10.5v3"/>"#,
        r#"<rect x="3.5" y="3.5" width="17" height="17" rx="3"/><circle cx="9" cy="9" r="1.6"/><path d="m20.5 15.5-4-4-9 9"/>"#,
    ]
    .map(|trace| {
        let dessin = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{trace}</svg>"#
        );
        Arc::from(dessin.into_bytes())
    })
});

impl Sujet {
    /// Sa page pose une question, et la note qui l'accompagne ne dit encore rien.
    pub fn page_sans_reponse(&self) -> bool {
        self.demande
            && (self.vues(None).iter().find(|vue| vue.genre == Genre::Page)).is_some_and(|page| {
                (self.note(&page.depot.cle, Genre::Page)).is_none_or(|note| note.est_vide())
            })
    }

    /// Ce qui se lance passe avant tout : c'est ce qu'on cherche des yeux.
    pub fn sorte(&self) -> Sorte {
        let vues = self.vues(None);
        if (vues.iter()).any(|vue| matches!(vue.genre, Genre::Jouer | Genre::Programme)) {
            return Sorte::Jeu;
        }
        if self.page_sans_reponse() {
            return Sorte::Question;
        }
        match self.genre() {
            Some(Genre::Film) => Sorte::Film,
            Some(Genre::Musique) => Sorte::Son,
            Some(Genre::Dessins | Genre::Carte) => Sorte::Images,
            _ => Sorte::Document,
        }
    }
}

/// Une de ces pages pose une question. Une page livrée ne change plus : on ne la lit qu'une fois.
pub fn demandent(dossier: &Path, pages: impl IntoIterator<Item = String>) -> bool {
    static LUES: LazyLock<Mutex<HashMap<PathBuf, bool>>> = LazyLock::new(Mutex::default);
    pages.into_iter().any(|page| {
        let chemin = dossier.join(page);
        let mut lues = LUES.lock().unwrap_or_else(|erreur| erreur.into_inner());
        if let Some(demande) = lues.get(&chemin) {
            return *demande;
        }
        // Pas encore arrivée : on la relira.
        let Ok(octets) = std::fs::read(&chemin) else {
            return false;
        };
        let demande = pose_une_question(&String::from_utf8_lossy(&octets));
        lues.insert(chemin, demande);
        demande
    })
}

/// Avec le style des documents, une question est une carte `trancher`, sans `fait`, ou une pièce qui porte
/// `data-question`.
fn pose_une_question(page: &str) -> bool {
    if page.contains(" data-question=") {
        return true;
    }
    page.split("class=").skip(1).any(|suite| {
        let mut signes = suite.chars();
        let Some(guillemet) = signes.next().filter(|signe| matches!(signe, '"' | '\'')) else {
            return false;
        };
        let classes = signes.as_str().split(guillemet).next().unwrap_or_default();
        let porte = |nom| classes.split_whitespace().any(|classe| classe == nom);
        porte("trancher") && !porte("fait")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bibliotheque;

    #[test]
    fn une_question_se_reconnait_dans_la_page() {
        assert!(pose_une_question(r#"<section class="carte trancher">"#));
        assert!(pose_une_question(
            r#"<div class='options' data-question="Laquelle ?">"#
        ));
        assert!(!pose_une_question(
            r#"<section class="carte trancher fait">"#
        ));
        assert!(!pose_une_question("<p>.trancher { } à trancher</p>"));
    }

    /// Un livrable d'une vue, et la page qu'il montre.
    fn livrer(racine: &Path, cle: &str, vues: &str) {
        let depot = racine.join(cle).join("2026-12-24-2000-agent");
        std::fs::create_dir_all(&depot).unwrap();
        let json = format!(
            r#"{{ "sujet": "{cle}", "fil": "Agent", "date": "2026-12-24T20:00:00Z", "vues": [{vues}] }}"#
        );
        std::fs::write(depot.join("depot.json"), json).unwrap();
        std::fs::write(depot.join("a.html"), r#"<div class="trancher">"#).unwrap();
        std::fs::write(depot.join("b.html"), "<p>Lire</p>").unwrap();
    }

    #[test]
    fn la_sorte_vient_de_ce_que_le_livrable_contient() {
        let racine = tempfile::tempdir().unwrap();
        let page = r#"{ "vue": "page", "fichier": "a.html" }"#;
        let lire = r#"{ "vue": "page", "fichier": "b.html" }"#;
        let jeu = r#"{ "vue": "jouer", "programme": "jeu.exe" }"#;
        let film = r#"{ "vue": "film", "fichier": "a.mp4" }"#;
        let dessins = r#"{ "vue": "dessins", "elements": [{ "fichier": "a.png" }] }"#;
        let musique = r#"{ "vue": "musique", "fichier": "a.ogg" }"#;
        let attendus = [
            ("jeu", format!("{page}, {jeu}"), Sorte::Jeu),
            ("question", page.to_string(), Sorte::Question),
            ("document", lire.to_string(), Sorte::Document),
            ("film", film.to_string(), Sorte::Film),
            ("son", musique.to_string(), Sorte::Son),
            ("images", dessins.to_string(), Sorte::Images),
        ];
        for (cle, vues, _) in &attendus {
            livrer(racine.path(), cle, vues);
        }
        let mut biblio = bibliotheque::lire(racine.path());
        for (cle, _, sorte) in attendus {
            assert_eq!(biblio.sujet(cle).unwrap().sorte(), sorte, "{cle}");
        }
        // Répondu, ce n'est plus une question.
        let sujet = biblio.sujet_a_changer("question").unwrap();
        let note = (sujet.note_a_ecrire("2026-12-24-2000-agent", Genre::Page)).unwrap();
        note.texte = "La première.".into();
        assert_eq!(sujet.sorte(), Sorte::Document);
    }
}
