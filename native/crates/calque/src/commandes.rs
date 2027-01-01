//! Ce qu'un agent demande à Calque sans ouvrir de fenêtre : déposer un livrable, lire les notes, ranger la
//! liste, poser son mode d'emploi. De quoi travailler sur le même ordinateur, sans autre outil que
//! `Calque.exe`.

mod rangement;
mod regroupement;
mod revue;

pub use rangement::ARanger;

use crate::bibliotheque::{self, Bibliotheque, Etat, Sujet, cle, nom_de, reste_dans_le_depot};
use crate::chantiers::nom_de_chantier;
use crate::depot::{self, Depot, Element, Genre};
use crate::document;
use crate::programme::{self, AVoir, Demande};
use crate::rayons::{cle_du_rayon, est_les_archives, nom_valable};
use crate::reglages;
use crate::retours::{Avis, Retour};
use crate::systeme;
use crate::temps;
use crate::vignette;
use jiff::{SignedDuration, Timestamp};
use serde_json::Value;
use std::fs::File;
use std::io::{BufReader, Read, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Chaque commande, et ce qu'elle fait.
pub const COMMANDES: [(&str, &str); 13] = [
    (
        "--notes [subject or thread]",
        "gives the notes waiting for a follow-up, and where their photos are",
    ),
    (
        "--montrer [subject]",
        "brings Calque to this subject, without covering the other windows. With no subject, says what \
            it can show",
    ),
    ("--vue <view>", "after --montrer: on this view"),
    (
        "--element <title>",
        "after --montrer: on this drawing, map or chapter, by title or number",
    ),
    (
        "--accueil",
        "brings Calque to its home screen, where what is new shows, without covering the other \
            windows. A delivery does it on its own",
    ),
    (
        "--rangement",
        "says how the list is organised: its folders, its workstreams, and what is in each one",
    ),
    (
        "--ranger <subject> --dossier <name>",
        "puts one or more subjects in a folder of the list. “Archives” archives them, “none” takes \
            them out",
    ),
    (
        "--chantier <name>",
        "after --ranger: puts them in a workstream, the goal they serve together. “none” leaves them on \
            their own",
    ),
    (
        "--force",
        "after --ranger: also moves what the person arranged themselves. Only when they asked for it",
    ),
    (
        "--revue",
        "helps put the list back in order: what no longer opens, what is out of date, what to group, \
            and what each subject shows",
    ),
    (
        "--verifier <folder>",
        "says what a delivery is missing, without storing anything",
    ),
    (
        "--deposer <folder>",
        "checks it, then stores a copy among the deliverables",
    ),
    (
        "--skill <project>",
        "puts the agents' guide in a project, or updates it",
    ),
];

/// Ce qu'on colle à son agent, une fois par projet. Il marche sur tous les ordinateurs, où que Calque soit
/// installé. Le même est dans README.md.
pub const MESSAGE: &str = "\
From now on, we use Calque in this project. It is a Windows application, installed on this computer: you deliver your work to it, I try it, and I leave my notes there.

1. Find it. Its path is written in %LOCALAPPDATA%\\Calque\\programme.txt. If it is not there, look for Calque.exe on the computer.
2. From the root of the project, run it with “--skill .”. It opens no window: it puts its guide in .agents\\skills\\calque, and in .claude\\skills\\calque too.
3. Read the SKILL.md it has just put there, and do what it asks for a new project. Keep talking to me, and write what you deliver, in the language I use with you.";

/// La skill, dans le programme lui-même : elle dit toujours ce que cette version sait faire.
const SKILL: [(&str, &str); 7] = [
    ("SKILL.md", include_str!("../../../../skill/SKILL.md")),
    ("depot.md", include_str!("../../../../skill/depot.md")),
    ("document.md", include_str!("../../../../skill/document.md")),
    (
        "document/modele.html",
        include_str!("../../../../skill/document/modele.html"),
    ),
    ("jeu.md", include_str!("../../../../skill/jeu.md")),
    ("fiche.md", include_str!("../../../../skill/fiche.md")),
    ("calque.gd", include_str!("../../../../godot/calque.gd")),
];
/// Où les agents cherchent leurs skills dans un projet : Claude Code, puis presque tous les autres.
const SKILLS: [(&str, &str); 2] = [
    (".claude/skills", "for Claude Code"),
    (
        ".agents/skills",
        "for Codex, Cursor, Copilot, Gemini CLI and almost all the others",
    ),
];
const IMAGES: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp"];
/// La fiche du projet, que l'agent écrit une fois et que la personne peut corriger.
const FICHE: &str = "CALQUE.md";
/// La première version de Godot dont un jeu exporté s'ouvre dans une autre fenêtre (`--wid`).
const GODOT: (u32, u32) = (4, 4);

#[derive(Clone, Debug, PartialEq)]
pub enum Commande {
    Verifier(PathBuf),
    Deposer(PathBuf),
    Notes(Option<String>),
    Montrer(AMontrer),
    Accueil,
    Rangement,
    Revue,
    Ranger(ARanger),
    Skill(PathBuf),
    Aide,
}

impl Commande {
    /// Elle a quelque chose à montrer : si Calque est fermé, il s'ouvre dans la barre des tâches.
    pub fn reveille(&self) -> bool {
        match self {
            Self::Deposer(_) | Self::Accueil => true,
            Self::Montrer(voulu) => voulu.sujet.is_some(),
            _ => false,
        }
    }
}

/// Ce qu'il faut montrer, dans les mots de l'agent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AMontrer {
    pub sujet: Option<String>,
    pub vue: Option<String>,
    /// Le titre d'un élément, ou son numéro à partir de 1.
    pub element: Option<String>,
}

/// Un fichier de la skill, tel que cette version de Calque le donne aux agents.
pub fn de_la_skill(nom: &str) -> &'static str {
    SKILL
        .iter()
        .find(|(autre, _)| *autre == nom)
        .map_or("", |(_, texte)| texte)
}

/// Fait ce qui est demandé. Rend ce qu'il faut écrire : `Err` si ça n'a pas pu se faire.
pub fn faire(commande: &Commande, livrables: &Path) -> Result<String, String> {
    match commande {
        Commande::Verifier(dossier) => {
            let examen = Examen::faire(dossier, livrables);
            examen.dire(|_, _| Ok("Everything is fine.".to_string()))
        }
        Commande::Deposer(dossier) => {
            let examen = Examen::faire(dossier, livrables);
            examen.dire(|depot, json| {
                let cible = ranger(dossier, depot, json, livrables, Timestamp::now())
                    .map_err(|erreur| format!("Nothing was delivered: {erreur}"))?;
                let biblio = bibliotheque::lire(livrables);
                let ou = rangement::ou_est(&biblio, &depot.sujet);
                let partis = rangement::remplaces(&biblio, depot);
                let autour = regroupement::autour(&biblio, &depot.sujet);
                Ok(format!(
                    "Delivered: {}\nCalque shows it on its home screen within seconds, and in the list{ou}.{partis}{autour}",
                    cible.display()
                ))
            })
        }
        Commande::Notes(quoi) => notes(
            &bibliotheque::lire(livrables),
            quoi.as_deref(),
            Timestamp::now(),
        ),
        Commande::Montrer(voulu) => montrer(
            &bibliotheque::lire(livrables),
            voulu,
            &reglages::dossier(),
            programme::REPONSE,
        ),
        Commande::Accueil => aller_a_l_accueil(&reglages::dossier(), programme::REPONSE),
        Commande::Rangement => Ok(rangement::montrer(
            &bibliotheque::lire(livrables),
            Timestamp::now(),
        )),
        Commande::Revue => Ok(revue::passer(
            &bibliotheque::lire(livrables),
            Timestamp::now(),
        )),
        Commande::Ranger(voulu) => rangement::ranger(livrables, voulu),
        Commande::Skill(projet) => poser_la_skill(projet),
        Commande::Aide => Ok(aide()),
    }
}

/// Toutes les commandes, telles qu'on les tape.
fn aide() -> String {
    let toutes = || [("", "opens Calque")].into_iter().chain(COMMANDES);
    let large = toutes().map(|(commande, _)| commande.chars().count()).max();
    let large = large.unwrap_or_default();
    let lignes: String = toutes()
        .map(|(commande, fait)| format!("Calque.exe {commande:<large$}  {fait}\n"))
        .collect();
    lignes + "\n--livrables <folder>, as well: a deliverables folder other than Calque's own."
}

/// Un dossier regardé avant d'être déposé.
#[derive(Default)]
struct Examen {
    /// Le dépôt, et son fichier tel qu'il est écrit.
    depot: Option<(Depot, Value)>,
    /// Ce qui empêche de le déposer.
    erreurs: Vec<String>,
    /// Ce qui mérite un coup d'œil.
    remarques: Vec<String>,
}

impl Examen {
    fn faire(dossier: &Path, livrables: &Path) -> Self {
        let mut examen = Self::default();
        if let Err(erreur) = examen.lire(dossier, livrables) {
            examen.erreurs.push(erreur);
        }
        examen
    }

    /// Les remarques, puis la suite si rien ne s'y oppose.
    fn dire(
        &self,
        suite: impl FnOnce(&Depot, &Value) -> Result<String, String>,
    ) -> Result<String, String> {
        let mut dit: String = self
            .remarques
            .iter()
            .map(|remarque| format!("Worth knowing: {remarque}\n"))
            .collect();
        match &self.depot {
            Some((depot, json)) if self.erreurs.is_empty() => {
                suite(depot, json).map(|suite| dit + &suite)
            }
            _ => {
                dit.push_str("To fix:");
                for erreur in &self.erreurs {
                    dit.push_str("\n- ");
                    dit.push_str(erreur);
                }
                Err(dit)
            }
        }
    }

    fn lire(&mut self, dossier: &Path, livrables: &Path) -> Result<(), String> {
        let fichier = dossier.join(depot::FICHIER);
        let texte = std::fs::read_to_string(&fichier)
            .map_err(|erreur| format!("{} cannot be read: {erreur}", fichier.display()))?;
        let (depot, problemes) = Depot::lire(&texte)?;
        let json: Value = serde_json::from_str(texte.trim_start_matches('\u{feff}'))
            .map_err(|e| e.to_string())?;
        self.erreurs.extend(problemes);
        self.champs_inconnus(&json);
        for (champ, valeur) in [("sujet", &depot.sujet), ("fil", &depot.fil)] {
            if cle(valeur).is_empty() {
                self.erreurs.push(format!("“{champ}” is empty"));
            }
        }
        if let Some(date) = depot.date.as_deref()
            && temps::lire(date).is_none()
        {
            self.erreurs.push(format!(
                "the date “{date}” cannot be read: write 2026-12-24T22:10:00Z, or nothing for now"
            ));
        }
        if !depot.dossier.is_empty()
            && let Err(erreur) = nom_valable(&depot.dossier)
        {
            self.erreurs.push(format!("“dossier”: {erreur}"));
        }
        if depot.change.is_empty() {
            self.remarques
                .push("“change” is empty: nothing will say what is new".to_string());
        }
        if depot.a_regarder.is_empty() {
            self.remarques
                .push("“a_regarder” is empty: nothing will say what you want to know".to_string());
        }
        if depot.vues.is_empty() {
            self.erreurs
                .push("no view: there would be nothing to show".to_string());
        }
        if depot.paquet.is_some() {
            self.erreurs
                .push("“paquet” is added by the packing tool, never by hand".to_string());
        }
        for vue in &depot.vues {
            for (rang, element) in vue.elements.iter().enumerate() {
                let ou = if vue.elements.len() > 1 {
                    format!("{} {}", vue.genre.cle(), rang + 1)
                } else {
                    vue.genre.cle().to_string()
                };
                self.element(dossier, vue.genre, element, &ou);
            }
        }
        match &depot.image {
            Some(image) => self.fichier(dossier, image, IMAGES, "image"),
            None if !vignette::en_a_une(dossier, &depot) => self
                .remarques
                .push("no image to show on the home screen: name one in “image”".to_string()),
            None => {}
        }
        self.sans_style(dossier, &depot);
        self.inutiles(dossier, &depot);
        self.deja_la(&depot, livrables);
        self.depot = Some((depot, json));
        Ok(())
    }

    fn element(&mut self, dossier: &Path, genre: Genre, element: &Element, ou: &str) {
        let formats: &[&str] = match genre {
            Genre::Carte | Genre::Dessins => IMAGES,
            Genre::Fiche => &["md", "txt"],
            Genre::Page => &["html", "htm"],
            Genre::Film => &["mp4", "webm"],
            Genre::Musique => &["mp3", "ogg", "wav", "m4a", "flac"],
            Genre::Jouer | Genre::Programme => &[],
        };
        let en_ligne = element
            .adresse
            .as_deref()
            .is_some_and(|adresse| adresse.starts_with("https://"));
        match (&element.fichier, genre) {
            (Some(fichier), _) => self.fichier(dossier, fichier, formats, ou),
            (None, Genre::Jouer | Genre::Programme) => {}
            (None, Genre::Page) if en_ligne => {}
            (None, Genre::Fiche) if !element.texte.is_empty() => {}
            (None, Genre::Page) => self
                .erreurs
                .push(format!("{ou}: it needs a “fichier”, or an https “adresse”")),
            (None, _) => self.erreurs.push(format!("{ou}: “fichier” is missing")),
        }
        if let Some(affiche) = &element.affiche {
            self.fichier(dossier, affiche, IMAGES, &format!("{ou}, affiche"));
        }
        if matches!(genre, Genre::Jouer | Genre::Programme) {
            self.programme(dossier, genre, element, ou);
        }
        if genre == Genre::Carte {
            self.plan(element, ou);
        }
    }

    fn fichier(&mut self, dossier: &Path, fichier: &str, formats: &[&str], ou: &str) {
        let format = Path::new(fichier)
            .extension()
            .map(|format| format.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let erreur = if !reste_dans_le_depot(fichier) || fichier.contains('\\') {
            format!("“{fichier}” must be a path inside the folder, with forward slashes /")
        } else if !dossier.join(fichier).is_file() {
            format!("“{fichier}” is missing")
        } else if !formats.is_empty() && !formats.contains(&format.as_str()) {
            format!(
                "Calque does not show “{fichier}”: it needs {}",
                formats.join(", ")
            )
        } else {
            return;
        };
        self.erreurs.push(format!("{ou}: {erreur}"));
    }

    fn programme(&mut self, dossier: &Path, genre: Genre, element: &Element, ou: &str) {
        if element.programme.is_empty() {
            self.erreurs.push(format!("{ou}: “programme” is missing"));
            return;
        }
        let Some(programme) = systeme::trouver_programme(dossier, &element.programme) else {
            self.erreurs.push(format!(
                "{ou}: “{}” does not exist",
                element.programme.join("”, “")
            ));
            return;
        };
        // Le dossier est copié ailleurs : un chemin qui en sort sans être complet ne mènerait plus à rien.
        if let Some(perdu) = element
            .programme
            .iter()
            .chain(&element.projet)
            .find(|chemin| {
                let entier = systeme::chemin_du_programme(Path::new(""), chemin);
                !entier.is_absolute() && !reste_dans_le_depot(chemin)
            })
        {
            self.erreurs.push(format!(
                "{ou}: “{perdu}” is outside the folder: write its full path"
            ));
        }
        if let Some(projet) = &element.projet {
            let projet = systeme::chemin_du_programme(dossier, projet);
            if !projet.join("project.godot").is_file() {
                self.erreurs
                    .push(format!("{ou}: no project.godot in {}", projet.display()));
            }
        } else if genre == Genre::Jouer {
            match version_de_godot(&programme) {
                Some(version) if version < GODOT => self.erreurs.push(format!(
                    "{ou}: this game was made with Godot {}.{}. Calque shows games from Godot {}.{} and later in its window",
                    version.0, version.1, GODOT.0, GODOT.1
                )),
                Some(_) => {}
                None => self.remarques.push(format!(
                    "{ou}: {} has its data neither inside nor beside it (.pck). If it comes from Godot, it will not open",
                    nom_de(&programme)
                )),
            }
        }
    }

    fn plan(&mut self, etage: &Element, ou: &str) {
        match &etage.repere {
            None => self.remarques.push(format!(
                "{ou}: without a “repere”, the place being looked at is lost when switching maps"
            )),
            Some(repere) if !repere.est_bon() => self
                .erreurs
                .push(format!("{ou}: in “repere”, “pas” cannot be zero")),
            Some(_) => {}
        }
        for lieu in &etage.lieux {
            if lieu.sur_image(etage.repere.as_ref()).is_none() {
                self.erreurs.push(format!(
                    "{ou}: “{}” cannot be placed: give x and z (x and y in 2D) with a “repere”, or “pixel”",
                    lieu.nom
                ));
            }
        }
    }

    /// Un champ mal écrit, ou mal placé, ne se verrait nulle part : Calque passe dessus sans rien dire.
    fn champs_inconnus(&mut self, json: &Value) {
        const DEPOT: &[&str] = &[
            "sujet",
            "fil",
            "dossier",
            "chantier",
            "remplace",
            "date",
            "titre",
            "image",
            "change",
            "a_regarder",
            "vues",
            "paquet",
        ];
        const VUE: &[&str] = &["vue", "elements"];
        const ELEMENT: &[&str] = &[
            "titre",
            "texte",
            "fichier",
            "adresse",
            "repere",
            "hauteurs",
            "en_premier",
            "lieux",
            "sortes",
            "programme",
            "projet",
            "arguments",
            "affiche",
        ];
        let mut chercher = |objet: &Value, connus: &[&[&str]]| {
            for champ in objet.as_object().into_iter().flat_map(|objet| objet.keys()) {
                if connus.iter().any(|connus| connus.contains(&champ.as_str())) {
                    continue;
                }
                let remarque = if ELEMENT.contains(&champ.as_str()) {
                    format!("“{champ}” is only read inside an element, not beside “elements”")
                } else {
                    format!("Calque does not know the field “{champ}”")
                };
                if !self.remarques.contains(&remarque) {
                    self.remarques.push(remarque);
                }
            }
        };
        chercher(json, &[DEPOT]);
        for vue in json["vues"].as_array().into_iter().flatten() {
            match vue["elements"].as_array() {
                None => chercher(vue, &[VUE, ELEMENT]),
                Some(elements) => {
                    chercher(vue, &[VUE]);
                    for element in elements {
                        chercher(element, &[ELEMENT]);
                    }
                }
            }
        }
    }

    /// Une page qui ne prend pas le style des documents est une scène du jeu, ou un oubli.
    fn sans_style(&mut self, dossier: &Path, depot: &Depot) {
        let libres: Vec<String> = pages(depot)
            .filter(|page| document::dossier(dossier, page).is_none())
            .map(|page| format!("“{page}”"))
            .collect();
        if !libres.is_empty() {
            self.remarques.push(format!(
                "without the document style: {}. That is normal for a scene of the game; for a document, \
                    see document.md",
                libres.join(", ")
            ));
        }
    }

    /// Une page ou un jeu ont des fichiers que `depot.json` ne cite pas. Ailleurs, c'est un oubli.
    fn inutiles(&mut self, dossier: &Path, depot: &Depot) {
        let mut cites = vec![depot::FICHIER.to_string()];
        cites.extend(depot.image.clone());
        for vue in &depot.vues {
            if matches!(vue.genre, Genre::Page | Genre::Jouer | Genre::Programme) {
                return;
            }
            for element in &vue.elements {
                cites.extend(element.fichier.iter().chain(&element.affiche).cloned());
            }
        }
        let inutiles: Vec<String> = fichiers(dossier)
            .into_iter()
            .filter(|fichier| !cites.contains(fichier))
            .collect();
        if let Some(premier) = inutiles.first() {
            self.remarques.push(format!(
                "no view shows “{premier}”{}",
                match inutiles.len() {
                    1 => String::new(),
                    n => format!(", nor {} other files", n - 1),
                }
            ));
        }
    }

    /// Un nom écrit autrement ouvre un sujet à part, sans que personne l'ait voulu. Et seul le dernier
    /// dépôt se lit : ce que disaient les précédents, s'ils n'ont pas reçu de note, risque de n'être
    /// jamais vu.
    fn deja_la(&mut self, depot: &Depot, livrables: &Path) {
        let biblio = bibliotheque::lire(livrables);
        let rayons = biblio.rayons();
        // Il est déjà dans un dossier, ou il va dans celui de son chantier.
        let range = (biblio.nomme(&depot.sujet).into_iter())
            .chain(biblio.membres(&depot.chantier))
            .filter_map(|sujet| biblio.rayon_de(sujet))
            .any(|nom| !est_les_archives(nom));
        if depot.dossier.is_empty() && !range && !rayons.is_empty() {
            self.remarques.push(format!(
                "the list has folders, and this subject is in none of them: name one in “dossier”. There is {}",
                enumerer(rayons.iter().map(|rayon| rayon.nom))
            ));
        }
        self.chantier(depot, &biblio);
        for nom in &depot.remplace {
            match biblio.nomme(nom) {
                _ if cle(nom) == cle(&depot.sujet) => self.erreurs.push(format!(
                    "“remplace”: “{nom}” is the subject of this delivery, which already replaces its own views"
                )),
                None => self.erreurs.push(format!(
                    "“remplace”: “{nom}” is not a subject of the list. There is {}",
                    enumerer(biblio.sujets.iter().map(|sujet| sujet.nom.as_str()))
                )),
                Some(ancien)
                    if (biblio.rayons.tenu(ancien)).is_some_and(|ici| !est_les_archives(ici)) =>
                {
                    self.remarques.push(format!(
                        "“{}” stays where it is: the person put it there themselves. If your work makes it \
                            out of date, tell them",
                        ancien.nom
                    ));
                }
                Some(ancien) if ancien.etat() == Etat::Note => self.remarques.push(format!(
                    "“{}” goes to the archives with a note waiting for a follow-up: read it first",
                    ancien.nom
                )),
                Some(_) => {}
            }
        }
        if let Some(voisins) = rangement::voisins(&biblio, depot) {
            self.remarques.push(voisins);
        }
        let Some(sujet) = biblio.nomme(&depot.sujet) else {
            let autres: Vec<String> = biblio
                .sujets
                .iter()
                .map(|sujet| format!("“{}”", sujet.nom))
                .collect();
            if !autres.is_empty() {
                self.remarques.push(format!(
                    "“{}” is a new subject. There is already {}",
                    depot.sujet,
                    autres.join(", ")
                ));
            }
            return;
        };
        let depuis = Timestamp::now() - SignedDuration::from_hours(24);
        let titres: Vec<String> = sujet
            .depots
            .iter()
            .filter(|autre| autre.depot.fil == depot.fil && autre.date > depuis)
            .filter(|autre| sujet.notes(&autre.cle).is_empty())
            .map(|autre| match autre.depot.titre.as_str() {
                "" => format!("“{}”", autre.cle),
                titre => format!("“{titre}”"),
            })
            .collect();
        if !titres.is_empty() {
            self.remarques.push(format!(
                "already delivered within a day, with no note in return: {}. Only the last delivery is read: its “change” \
                    must also say what the others brought",
                titres.join(", ")
            ));
        }
    }
}

/// Le but d'une livraison.
impl Examen {
    /// Un nouveau sujet dit quel but il sert. Déjà rangé, il n'a rien à redire.
    fn chantier(&mut self, depot: &Depot, biblio: &Bibliotheque) {
        let deja = biblio.nomme(&depot.sujet);
        if depot.chantier.is_empty() {
            if deja.is_none() {
                self.erreurs.push(regroupement::lequel(biblio, depot));
            }
            return;
        }
        let nom = match nom_de_chantier(&depot.chantier) {
            Ok(nom) => nom,
            Err(erreur) => {
                self.erreurs.push(format!("“chantier”: {erreur}"));
                return;
            }
        };
        match deja.and_then(|sujet| biblio.rayons.chantier_choisi(sujet)) {
            Some(ici) if cle_du_rayon(ici) != cle_du_rayon(&nom) => {
                let ou = if ici.is_empty() {
                    "on its own".to_string()
                } else {
                    format!("in the workstream “{ici}”")
                };
                self.remarques.push(format!(
                    "“{}” is already {ou}, chosen in the list: “chantier” does not move it, --ranger does",
                    depot.sujet
                ));
            }
            Some(_) => {}
            None if biblio.chantier_connu(&nom).is_some() => {}
            None => {
                if let Some(autre) = regroupement::sosie(biblio, &nom) {
                    self.remarques.push(format!(
                        "“{nom}” is a new workstream, and looks a lot like “{autre}”. The same goal? Write “{autre}”"
                    ));
                }
            }
        }
    }
}

/// Les fichiers des pages d'un dépôt.
fn pages(depot: &Depot) -> impl Iterator<Item = &str> {
    depot
        .vues
        .iter()
        .filter(|vue| vue.genre == Genre::Page)
        .flat_map(|vue| &vue.elements)
        .filter_map(|element| element.fichier.as_deref())
}

/// Les fichiers d'un dossier, avec des barres `/`. Ce qui commence par un point reste chez l'agent.
fn fichiers(dossier: &Path) -> Vec<String> {
    fn chercher(dossier: &Path, avant: &str, trouves: &mut Vec<String>) {
        for entree in std::fs::read_dir(dossier).into_iter().flatten().flatten() {
            let chemin = entree.path();
            let nom = nom_de(&chemin);
            if nom.starts_with('.') {
                continue;
            }
            if chemin.is_dir() {
                chercher(&chemin, &format!("{avant}{nom}/"), trouves);
            } else {
                trouves.push(format!("{avant}{nom}"));
            }
        }
    }
    let mut trouves = Vec::new();
    chercher(dossier, "", &mut trouves);
    trouves.sort();
    trouves
}

/// Range une copie du dossier parmi les livrables, et rend sa place.
fn ranger(
    source: &Path,
    depot: &Depot,
    json: &Value,
    livrables: &Path,
    maintenant: Timestamp,
) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(livrables)?;
    if source
        .canonicalize()?
        .starts_with(livrables.canonicalize()?)
    {
        return Err(std::io::Error::other(
            "this folder is already among the deliverables",
        ));
    }
    let date = depot
        .date
        .as_deref()
        .and_then(temps::lire)
        .unwrap_or(maintenant);
    let biblio = bibliotheque::lire(livrables);
    let deja = biblio.nomme(&depot.sujet);
    let sujet = deja.map_or_else(
        || livrables.join(cle(&depot.sujet)),
        |sujet| sujet.dossier.clone(),
    );
    let avant: Vec<PathBuf> = (deja.iter())
        .flat_map(|sujet| sujet.depots.iter().map(|depot| depot.dossier.clone()))
        .collect();
    let nom = format!("{}-{}", temps::pour_un_depot(date), cle(&depot.fil));
    let cible = (1..)
        .map(|rang| match rang {
            1 => sujet.join(&nom),
            rang => sujet.join(format!("{nom}-{rang}")),
        })
        .find(|cible| !cible.exists())
        .expect("il reste toujours un nom");
    std::fs::create_dir_all(&cible)?;
    for fichier in fichiers(source) {
        if fichier == depot::FICHIER {
            continue;
        }
        let arrivee = cible.join(&fichier);
        if let Some(dossier) = arrivee.parent() {
            std::fs::create_dir_all(dossier)?;
        }
        copier(&source.join(&fichier), &arrivee, &fichier, &avant)?;
    }
    for page in pages(depot) {
        document::poser(&cible, page)?;
    }
    let mut json = json.clone();
    json["date"] = Value::String(date.strftime("%Y-%m-%dT%H:%M:%SZ").to_string());
    // En dernier : tant qu'il n'est pas là, Calque ne montre pas le dépôt.
    let provisoire = cible.join("depot.tmp");
    std::fs::write(&provisoire, serde_json::to_string_pretty(&json)?)?;
    std::fs::rename(provisoire, cible.join(depot::FICHIER))?;
    Ok(cible)
}

/// Copie un fichier, ou le partage avec un dépôt d'avant s'il est le même : un jeu exporté pèse cent
/// mégaoctets, et d'une version à l'autre seules ses données changent.
fn copier(de: &Path, vers: &Path, nom: &str, avant: &[PathBuf]) -> std::io::Result<()> {
    let taille = de.metadata()?.len();
    let deja = avant.iter().map(|depot| depot.join(nom)).find(|deja| {
        deja.metadata().is_ok_and(|infos| infos.len() == taille)
            && pareils(de, deja).unwrap_or(false)
    });
    if let Some(deja) = deja
        && std::fs::hard_link(deja, vers).is_ok()
    {
        return Ok(());
    }
    std::fs::copy(de, vers).map(drop)
}

fn pareils(un: &Path, autre: &Path) -> std::io::Result<bool> {
    const MORCEAU: usize = 1 << 16;
    let [mut un, mut autre] = [File::open(un)?, File::open(autre)?].map(BufReader::new);
    loop {
        let mut lus = [Vec::with_capacity(MORCEAU), Vec::with_capacity(MORCEAU)];
        un.by_ref().take(MORCEAU as u64).read_to_end(&mut lus[0])?;
        autre
            .by_ref()
            .take(MORCEAU as u64)
            .read_to_end(&mut lus[1])?;
        if lus[0] != lus[1] {
            return Ok(false);
        }
        if lus[0].is_empty() {
            return Ok(true);
        }
    }
}

/// La version de Godot qui a exporté un jeu, écrite au début de ses données : dans le fichier `.pck` à
/// côté du programme, ou à la fin du programme lui-même.
fn version_de_godot(programme: &Path) -> Option<(u32, u32)> {
    const MARQUE: &[u8] = b"GDPC";
    let mut donnees = File::open(programme.with_extension("pck")).ok();
    if donnees.is_none() {
        // À la fin du programme : les données, leur taille, et la marque une seconde fois.
        let mut dedans = File::open(programme).ok()?;
        dedans.seek(SeekFrom::End(-12)).ok()?;
        let mut fin = [0; 12];
        dedans.read_exact(&mut fin).ok()?;
        let taille = u64::from_le_bytes(fin[..8].try_into().ok()?);
        if &fin[8..] != MARQUE {
            return None;
        }
        let debut = i64::try_from(taille).ok()?.checked_add(12)?;
        dedans.seek(SeekFrom::End(-debut)).ok()?;
        donnees = Some(dedans);
    }
    // La marque, la version du format, puis celle de Godot.
    let mut tete = [0; 16];
    donnees?.read_exact(&mut tete).ok()?;
    let nombre = |ou: usize| Some(u32::from_le_bytes(tete[ou..ou + 4].try_into().ok()?));
    (&tete[..4] == MARQUE).then_some(())?;
    Some((nombre(8)?, nombre(12)?))
}

/// Les notes qui attendent une suite : celles d'un sujet, celles laissées à un fil, ou toutes.
fn notes(
    biblio: &Bibliotheque,
    quoi: Option<&str>,
    maintenant: Timestamp,
) -> Result<String, String> {
    let voulu = quoi.map(|quoi| (biblio.nomme(quoi), cle(quoi)));
    let compte = |sujet: &Sujet, fil: &str| match &voulu {
        None => true,
        Some((Some(voulu), _)) => voulu.cle == sujet.cle,
        Some((None, voulu)) => *voulu == cle(fil),
    };
    if let Some(quoi) = quoi
        && !(biblio.sujets.iter())
            .any(|sujet| (sujet.depots.iter()).any(|depot| compte(sujet, &depot.depot.fil)))
    {
        let sujets = biblio.sujets.iter().map(|sujet| sujet.nom.as_str());
        return Err(format!(
            "No subject and no thread is called “{quoi}”. The subjects: {}.",
            enumerer(sujets)
        ));
    }
    let attendent: Vec<String> = (biblio.sujets.iter())
        .flat_map(|sujet| en_attente(sujet).into_iter().map(move |note| (sujet, note)))
        .filter(|(sujet, note)| compte(sujet, &note.fil))
        .map(|(sujet, note)| dire_la_note(sujet, note, maintenant))
        .collect();
    let mut texte = match attendent.len() {
        0 => "No note is waiting for a follow-up.".to_string(),
        1 => format!("One note is waiting for a follow-up.\n\n{}", attendent[0]),
        n => format!(
            "{n} notes are waiting for a follow-up.\n\n{}",
            attendent.join("\n\n")
        ),
    };
    let bons = (biblio.sujets.iter()).filter_map(|sujet| {
        let vues: Vec<&str> = (sujet.vues(None).iter())
            .filter(|vue| compte(sujet, &vue.depot.depot.fil))
            .filter(|vue| {
                (sujet.note(&vue.depot.cle, vue.genre)).is_some_and(|note| note.avis == Avis::Bon)
            })
            .map(|vue| vue.genre.nom())
            .collect();
        (!vues.is_empty()).then(|| format!("“{}” ({})", sujet.nom, vues.join(", ")))
    });
    let bons: Vec<String> = bons.collect();
    if !bons.is_empty() {
        texte.push_str(&format!("\n\nAll good: {}.", bons.join(", ")));
    }
    Ok(texte)
}

/// Une note, avec la vue, le dépôt et le jour dont elle parle.
fn dire_la_note(sujet: &Sujet, note: &Retour, maintenant: Timestamp) -> String {
    let vue = (note.vue).map_or(String::new(), |vue| format!(", view {}", vue.nom()));
    let titre = (sujet.depots.iter())
        .find(|depot| depot.cle == note.depot && !depot.depot.titre.is_empty())
        .map_or(String::new(), |depot| format!(", “{}”", depot.depot.titre));
    let quand = (note.quand()).map_or(String::new(), |quand| {
        format!(" Last change: {}.", temps::long(quand, maintenant))
    });
    format!(
        "## {}{vue}\nDelivery {}{titre}, by {}.{quand}\n\n{}",
        sujet.nom,
        note.depot,
        note.fil,
        note.en_clair()
    )
}

/// Les notes d'un sujet qui demandent quelque chose, de la plus ancienne à la plus récente : sur ce qu'il
/// montre encore, ou écrites depuis le dernier dépôt du même fil. Un « C'est bon » clôt celles d'avant,
/// sur la même vue.
fn en_attente(sujet: &Sujet) -> Vec<&Retour> {
    let montrees = sujet.vues(None);
    let mut attendent: Vec<&Retour> = (sujet.retours.iter().enumerate())
        .filter(|(rang, note)| {
            // Les plus récentes sont devant.
            let close = sujet.retours[..*rang].iter().any(|apres| {
                (&apres.depot, apres.vue) == (&note.depot, note.vue)
                    && (apres.avis == Avis::Bon || apres.est_vide())
            });
            let montree = montrees.iter().any(|vue| {
                vue.depot.cle == note.depot && note.vue.is_none_or(|genre| genre == vue.genre)
            });
            let suivie = (sujet.depots.iter())
                .any(|depot| depot.depot.fil == note.fil && note.quand() < Some(depot.date));
            note.dit_quelque_chose() && !close && (montree || !suivie)
        })
        .map(|(_, note)| note)
        .collect();
    attendent.reverse();
    attendent
}

/// Demande au Calque ouvert de montrer ce que l'agent nomme.
fn montrer(
    biblio: &Bibliotheque,
    voulu: &AMontrer,
    profil: &Path,
    patience: Duration,
) -> Result<String, String> {
    let Some(nom) = &voulu.sujet else {
        return Ok(ce_qui_se_montre(biblio));
    };
    let (demande, quoi) = trouver(biblio, nom, voulu)?;
    let prise = programme::demander(profil, &Demande::Vue(demande), patience)
        .map_err(|erreur| format!("Calque could not be told: {erreur}"))?;
    Ok(if prise {
        format!(
            "Calque is going there: {quoi}. If the person is using it, it offers it to them first."
        )
    } else {
        format!(
            "Calque does not answer: it is probably closed. When it opens, it will go there: {quoi}."
        )
    })
}

/// Demande au Calque ouvert de revenir à l'accueil.
fn aller_a_l_accueil(profil: &Path, patience: Duration) -> Result<String, String> {
    let prise = programme::demander(profil, &Demande::Accueil, patience)
        .map_err(|erreur| format!("Calque could not be told: {erreur}"))?;
    let dit = if prise {
        "Calque is going to its home screen. If the person is using it, it waits until they are done."
    } else {
        "Calque does not answer: it is probably closed. It always opens on its home screen."
    };
    Ok(dit.to_string())
}

/// Trouve ce que l'agent nomme, et le redit avec les noms que la personne voit.
fn trouver(biblio: &Bibliotheque, nom: &str, voulu: &AMontrer) -> Result<(AVoir, String), String> {
    let sujet = biblio.nomme(nom).ok_or_else(|| {
        let sujets = biblio.sujets.iter().map(|sujet| sujet.nom.as_str());
        format!(
            "No subject is called “{nom}”. There is {}.",
            enumerer(sujets)
        )
    })?;
    let vues = sujet.vues(None);
    let vue = match &voulu.vue {
        None => bibliotheque::a_ouvrir(&vues),
        Some(nom) => (vues.iter())
            .find(|vue| vue.genre.cle() == cle(nom))
            .copied(),
    };
    let vue = vue.ok_or_else(|| {
        let vues = vues.iter().map(|vue| vue.genre.cle());
        format!(
            "“{}” does not have this view. There is {}.",
            sujet.nom,
            enumerer(vues)
        )
    })?;
    let mut quoi = format!("“{}”, view {}", sujet.nom, vue.genre.nom());
    let noms: Vec<String> = (0..vue.elements.len())
        .map(|rang| vue.nom_de_l_element(rang))
        .collect();
    let rang = match &voulu.element {
        None => None,
        Some(element) => {
            let rang = lequel(&noms, element).ok_or_else(|| {
                format!(
                    "I cannot tell which one to show for “{element}”. There is {}.",
                    enumerer(noms.iter().map(String::as_str))
                )
            })?;
            quoi.push_str(&format!(", “{}”", noms[rang]));
            Some(rang)
        }
    };
    let demande = AVoir {
        sujet: sujet.cle.clone(),
        vue: vue.genre,
        rang,
    };
    Ok((demande, quoi))
}

/// L'élément nommé : par son numéro, par son titre, ou par des mots qu'un seul titre contient.
fn lequel(noms: &[String], voulu: &str) -> Option<usize> {
    if let Ok(numero) = voulu.trim().parse::<usize>() {
        return numero.checked_sub(1).filter(|rang| *rang < noms.len());
    }
    let voulu = cle(voulu);
    let cles: Vec<String> = noms.iter().map(|nom| cle(nom)).collect();
    cles.iter().position(|nom| *nom == voulu).or_else(|| {
        let mut proches = (0..cles.len()).filter(|rang| cles[*rang].contains(&voulu));
        proches.next().filter(|_| proches.next().is_none())
    })
}

/// Tous les sujets, avec leurs vues.
fn ce_qui_se_montre(biblio: &Bibliotheque) -> String {
    if biblio.sujets.is_empty() {
        return "There is no deliverable to show yet.".to_string();
    }
    let sujets: Vec<String> = (biblio.sujets.iter())
        .map(|sujet| {
            let vues = sujet.vues(None);
            let vues: Vec<String> = (vues.iter())
                .map(|vue| match vue.elements.len() {
                    1 => vue.genre.cle().to_string(),
                    n => format!("{} ({n})", vue.genre.cle()),
                })
                .collect();
            format!("- {}: {}", sujet.nom, vues.join(", "))
        })
        .collect();
    format!("The subjects, and their views:\n{}", sujets.join("\n"))
}

/// « Aubépine », « La roue » et « Le village ».
fn enumerer<'a>(noms: impl Iterator<Item = &'a str>) -> String {
    let noms: Vec<String> = noms.map(|nom| format!("“{nom}”")).collect();
    match noms.split_last() {
        None => "none yet".to_string(),
        Some((dernier, [])) => dernier.clone(),
        Some((dernier, autres)) => format!("{} and {dernier}", autres.join(", ")),
    }
}

/// Pose la skill dans un projet, partout où un agent la cherche. Un dossier `skills` la reçoit
/// directement.
fn poser_la_skill(projet: &Path) -> Result<String, String> {
    if !projet.is_dir() {
        return Err(format!("{} is not a folder.", projet.display()));
    }
    let entier = std::path::absolute(projet).unwrap_or_else(|_| projet.to_path_buf());
    let chez: Vec<(PathBuf, &str)> = if nom_de(&entier) == "skills" {
        vec![(entier.clone(), "")]
    } else {
        (SKILLS.iter())
            .map(|(dossier, pour)| {
                (
                    dossier
                        .split('/')
                        .fold(entier.clone(), |ici, nom| ici.join(nom)),
                    *pour,
                )
            })
            .collect()
    };
    let mut dit = "Calque's guide is here:\n".to_string();
    for (skills, pour) in chez {
        let skill = skills.join("calque");
        ecrire_la_skill(&skill).map_err(|erreur| {
            format!(
                "The guide could not be put in {}: {erreur}",
                skill.display()
            )
        })?;
        let pour = if pour.is_empty() {
            String::new()
        } else {
            format!(", {pour}")
        };
        dit.push_str(&format!("- {}{pour}\n", skill.join("SKILL.md").display()));
    }
    if entier.join(FICHE).is_file() {
        dit.push_str(&format!(
            "Read it. The project sheet, {FICHE}, is already written: read it too."
        ));
    } else {
        dit.push_str(&format!(
            "Read it, and do what it asks for a new project: its sheet, {FICHE}, does not exist yet."
        ));
    }
    Ok(dit)
}

fn ecrire_la_skill(skill: &Path) -> std::io::Result<()> {
    let style = skill.join("document");
    std::fs::create_dir_all(&style)?;
    for (nom, texte) in SKILL {
        std::fs::write(skill.join(nom), texte)?;
    }
    for (nom, contenu) in document::FICHIERS {
        std::fs::write(style.join(nom), contenu)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retours;

    /// Un dossier à déposer : `depot.json`, et des fichiers.
    fn preparer(json: &str, fichiers: &[(&str, &[u8])]) -> tempfile::TempDir {
        let dossier = tempfile::tempdir().unwrap();
        std::fs::write(dossier.path().join(depot::FICHIER), json).unwrap();
        for (nom, contenu) in fichiers {
            let chemin = dossier.path().join(nom);
            std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
            std::fs::write(chemin, contenu).unwrap();
        }
        dossier
    }

    /// Le début des données d'un jeu, comme Godot les écrit.
    fn donnees(majeure: u32, mineure: u32) -> Vec<u8> {
        let mut donnees = b"GDPC".to_vec();
        for nombre in [3, majeure, mineure, 0] {
            donnees.extend(u32::to_le_bytes(nombre));
        }
        donnees
    }

    const COMBAT: &str = r#"{ "sujet": "Les combats", "fil": "Règles", "titre": "Trois combats",
        "chantier": "Bien viser",
        "change": "Les archers visent mieux.", "a_regarder": "Trop court ?",
        "vues": [ { "vue": "jouer", "elements": [
            { "titre": "Un", "programme": "jeu/Combat.exe", "arguments": ["--", "--combat", "1"] },
            { "titre": "Deux", "programme": "jeu/Combat.exe" } ] } ] }"#;

    #[test]
    fn un_depot_se_range_puis_se_relit() {
        let livrables = tempfile::tempdir().unwrap();
        let ici = livrables.path().join("livrables");
        let jeu = donnees(4, 8);
        let source = preparer(
            COMBAT,
            &[
                ("jeu/Combat.exe", b"MZ".as_slice()),
                ("jeu/Combat.pck", jeu.as_slice()),
                (".git/config", b"prive".as_slice()),
            ],
        );
        let deposer = Commande::Deposer(source.path().to_path_buf());
        let dit = faire(&deposer, &ici).unwrap();
        assert!(dit.contains("Delivered: "), "{dit}");
        let biblio = bibliotheque::lire(&ici);
        let depot = &biblio.sujet("les-combats").unwrap().depots[0];
        assert!(depot.cle.ends_with("-regles"), "{}", depot.cle);
        assert_eq!(depot.problemes, Vec::<String>::new());
        assert!(
            depot.depot.date.is_some(),
            "la date est écrite pour l'agent"
        );
        assert_eq!(depot.chemin("jeu/Combat.exe").metadata().unwrap().len(), 2);
        assert!(!depot.chemin(".git").exists());
        // Une seconde livraison dans la même minute a sa place, et rappelle la première.
        let dit = faire(&deposer, &ici).unwrap();
        assert!(
            dit.contains("with no note in return: “Trois combats”"),
            "{dit}"
        );
        assert_eq!(bibliotheque::lire(&ici).sujets[0].depots.len(), 2);
        // Un nom écrit autrement ouvrirait un sujet à part.
        let autre = preparer(
            r#"{ "sujet": "Combats", "fil": "Règles", "chantier": "Bien viser", "vues": [ { "vue": "fiche", "texte": "Ici." } ] }"#,
            &[],
        );
        let dit = faire(&Commande::Verifier(autre.path().into()), &ici).unwrap();
        assert!(
            dit.contains("“Combats” is a new subject. There is already “Les combats”"),
            "{dit}"
        );
        // Ce qui est déjà rangé ne se range pas deux fois.
        let encore = Commande::Deposer(depot.dossier.clone());
        assert!(faire(&encore, &ici).unwrap_err().contains("already among"));
    }

    #[test]
    fn tout_ce_qui_manque_se_dit_d_un_coup() {
        let vide = tempfile::tempdir().unwrap();
        let verifier = |json: &str, fichiers: &[(&str, &[u8])]| {
            let source = preparer(json, fichiers);
            faire(&Commande::Verifier(source.path().into()), vide.path())
        };
        let dit = verifier(
            r#"{ "sujet": " ", "fil": "Règles", "date": "hier", "auteur": "moi", "vues": [
                { "vue": "carte", "fichier": "plan.png", "lieux": [ { "nom": "Le camp", "x": 1, "y": 2 } ] },
                { "vue": "dessins", "affiche": "a.png", "elements": [ { "fichier": "a.psd" }, { "fichiers": "b.png" } ] },
                { "vue": "page", "adresse": "http://exemple.fr" },
                { "vue": "jouer", "programme": "../Combat.exe" },
                { "vue": "hologramme" } ] }"#,
            &[("plan.png", b"".as_slice()), ("a.psd", b"".as_slice())],
        )
        .unwrap_err();
        for attendu in [
            "“sujet” is empty",
            "the date “hier” cannot be read",
            "carte: “Le camp” cannot be placed",
            "dessins 1: Calque does not show “a.psd”: it needs png,",
            "dessins 2: “fichier” is missing",
            "page: it needs a “fichier”, or an https “adresse”",
            "jouer: “../Combat.exe” does not exist",
            "hologramme",
            "Worth knowing: “change” is empty",
            "does not know the field “auteur”",
            "does not know the field “fichiers”",
            "“affiche” is only read inside an element",
        ] {
            assert!(dit.contains(attendu), "« {attendu} » manque dans :\n{dit}");
        }
        assert!(verifier("{", &[]).unwrap_err().contains("depot.json"));
        let dit = verifier(
            r#"{ "sujet": "Les unités", "fil": "Dessin", "chantier": "Les dessiner", "change": "Deux.", "a_regarder": ["Leur taille."],
                 "vues": [ { "vue": "dessins", "fichier": "a.png" } ] }"#,
            &[("a.png", b"".as_slice()), ("b.png", b"".as_slice())],
        );
        assert_eq!(
            dit.unwrap(),
            "Worth knowing: no image to show on the home screen: name one in “image”\nWorth knowing: \
             no view shows “b.png”\nEverything is fine."
        );
        assert!(!vide.path().join("les-unites").exists());
    }

    #[test]
    fn un_jeu_trop_ancien_se_reconnait_a_ses_donnees() {
        let dossier = tempfile::tempdir().unwrap();
        let programme = dossier.path().join("Combat.exe");
        std::fs::write(&programme, "MZ, et rien derrière").unwrap();
        assert_eq!(version_de_godot(&programme), None);
        std::fs::write(dossier.path().join("Combat.pck"), donnees(4, 3)).unwrap();
        assert_eq!(version_de_godot(&programme), Some((4, 3)));
        std::fs::remove_file(dossier.path().join("Combat.pck")).unwrap();
        // Les données dans le programme : derrière elles, leur taille et la marque.
        let dedans = donnees(4, 6);
        let mut entier = b"MZ".to_vec();
        entier.extend(&dedans);
        entier.extend((dedans.len() as u64).to_le_bytes());
        entier.extend(b"GDPC");
        std::fs::write(&programme, entier).unwrap();
        assert_eq!(version_de_godot(&programme), Some((4, 6)));
    }

    #[test]
    fn un_fichier_deja_livre_ne_prend_pas_deux_fois_sa_place() {
        let dossier = tempfile::tempdir().unwrap();
        let ecrire = |nom: &str, contenu: &[u8]| {
            let chemin = dossier.path().join(nom);
            std::fs::create_dir_all(chemin.parent().unwrap()).unwrap();
            std::fs::write(&chemin, contenu).unwrap();
            chemin
        };
        let long = vec![7_u8; 200_000];
        ecrire("avant/jeu.exe", &long);
        let avant = [dossier.path().join("avant")];
        let vers = dossier.path().join("copie.exe");
        copier(&ecrire("neuf.exe", &long), &vers, "jeu.exe", &avant).unwrap();
        assert_eq!(std::fs::read(&vers).unwrap(), long);
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt as _;
            assert_eq!(vers.metadata().unwrap().nlink(), 2, "partagé, pas copié");
        }
        let mut autre = long.clone();
        autre[199_999] = 8;
        let vers = dossier.path().join("autre.exe");
        copier(&ecrire("neuf.exe", &autre), &vers, "jeu.exe", &avant).unwrap();
        assert_eq!(std::fs::read(&vers).unwrap(), autre);
    }

    #[test]
    fn les_notes_en_attente_sont_celles_sans_suite() {
        let racine = tempfile::tempdir().unwrap();
        let deposer = |fil: &str, quand: &str, vue: &str| {
            let json = format!(
                r#"{{ "sujet": "Les combats", "fil": "{fil}", "titre": "{fil} {vue}", "date": "{quand}",
                      "vues": [ {{ "vue": "{vue}", "texte": "x" }} ] }}"#
            );
            let (depot, _) = Depot::lire(&json).unwrap();
            let json = serde_json::from_str(&json).unwrap();
            let source = tempfile::tempdir().unwrap();
            let ou = ranger(
                source.path(),
                &depot,
                &json,
                racine.path(),
                Timestamp::now(),
            )
            .unwrap();
            nom_de(&ou)
        };
        let ecrire = |depot: &str, vue: Genre, avis: Avis, texte: &str, quand: &str| {
            let sujet = racine.path().join("les-combats");
            let mut note = retours::d_essai(&sujet, depot, vue, avis, texte, quand);
            note.fil = "Règles".into();
            note.enregistrer(&sujet, temps::lire(quand).unwrap())
                .unwrap();
        };
        let attendent = || {
            let biblio = bibliotheque::lire(racine.path());
            let textes = en_attente(&biblio.sujets[0]);
            textes.iter().map(|r| r.texte.clone()).collect::<Vec<_>>()
        };
        let (fiche, reprendre) = (Genre::Fiche, Avis::AReprendre);
        let un = deposer("Règles", "2026-12-24T10:00:00Z", "fiche");
        // Avant la version 1.0, une vue pouvait recevoir deux avis de suite : les deux comptent.
        ecrire(&un, fiche, reprendre, "trop long", "2026-12-24T11:00:00Z");
        ecrire(&un, fiche, reprendre, "et trop dur", "2026-12-24T11:05:00Z");
        assert_eq!(attendent(), ["trop long", "et trop dur"]);
        // Une suite est arrivée ; la note écrite juste après, sur l'ancien, compte encore.
        let deux = deposer("Règles", "2026-12-24T12:00:00Z", "fiche");
        assert_eq!(attendent(), Vec::<String>::new());
        let apres = "2026-12-24T12:01:00Z";
        ecrire(&un, fiche, reprendre, "l'ancien était mieux", apres);
        assert_eq!(attendent(), ["l'ancien était mieux"]);
        // Une autre vue ne répond pas à une note sur la fiche, et ne la clôt pas.
        ecrire(
            &deux,
            fiche,
            reprendre,
            "manque un titre",
            "2026-12-24T12:30:00Z",
        );
        let trois = deposer("Règles", "2026-12-24T13:00:00Z", "page");
        ecrire(&trois, Genre::Page, Avis::Bon, "", "2026-12-24T13:30:00Z");
        assert_eq!(attendent(), ["manque un titre"]);

        let biblio = bibliotheque::lire(racine.path());
        let maintenant = temps::lire("2026-12-24T14:00:00Z").unwrap();
        let dire = |quoi| notes(&biblio, Some(quoi), maintenant);
        let dit = dire("les Combats").unwrap();
        let debut = "One note is waiting for a follow-up.\n\n## Les combats, view Text\nDelivery \
                     2026-12-24-1200-regles, “Règles fiche”, by Règles. Last change: ";
        assert!(dit.starts_with(debut), "{dit}");
        let fin = ".\n\nmanque un titre\n\nAll good: “Les combats” (Page).";
        assert!(dit.ends_with(fin), "{dit}");
        assert_eq!(dire("Règles").unwrap(), dit, "un fil demande les siennes");
        assert!(
            dire("autre")
                .unwrap_err()
                .contains("The subjects: “Les combats”.")
        );

        ecrire(&deux, fiche, Avis::Bon, "", "2026-12-24T14:00:00Z");
        assert_eq!(attendent(), Vec::<String>::new());
        ecrire(
            &deux,
            fiche,
            Avis::Bon,
            "sauf la fin",
            "2026-12-24T14:05:00Z",
        );
        assert_eq!(
            attendent(),
            ["sauf la fin"],
            "« C'est bon », et quelque chose à lire"
        );
    }

    #[test]
    fn un_sujet_se_trouve_par_le_nom_qu_on_lit() {
        // Son dossier sur le disque s'appelle autrement.
        let racine = tempfile::tempdir().unwrap();
        let ici = racine.path();
        let depot = ici.join("cabane/2026-12-24-1000-world");
        std::fs::create_dir_all(&depot).unwrap();
        let fiche = r#"{ "sujet": "La cabane", "fil": "World", "vues": [ { "vue": "fiche", "texte": "Ici." } ] }"#;
        std::fs::write(depot.join("depot.json"), fiche).unwrap();
        let a_ranger = ARanger {
            quoi: vec!["La cabane".into()],
            dossier: Some("Lieux".into()),
            chantier: Some("La cabane".into()),
            ..ARanger::default()
        };
        let dit = faire(&Commande::Ranger(a_ranger), ici);
        assert_eq!(
            dit,
            Ok(
                "In the workstream “La cabane”: “La cabane”.\nIn the folder “Lieux”: “La cabane”."
                    .into()
            )
        );
        assert!(faire(&Commande::Notes(Some("la cabane".into())), ici).is_ok());
        // La suite va avec le reste, pas dans un second sujet du même nom.
        let suite = preparer(fiche, &[]);
        let dit = faire(&Commande::Deposer(suite.path().into()), ici).unwrap();
        assert!(dit.ends_with(", in the folder “Lieux”."), "{dit}");
        let biblio = bibliotheque::lire(ici);
        assert_eq!(biblio.sujets.len(), 1);
        assert_eq!(biblio.sujets[0].depots.len(), 2);
    }

    #[test]
    fn un_agent_nomme_ce_qu_il_veut_montrer() {
        let racine = tempfile::tempdir().unwrap();
        let depot = racine.path().join("la-cabane/2026-12-24-1000-world");
        std::fs::create_dir_all(&depot).unwrap();
        let json = r#"{ "sujet": "La cabane", "fil": "World", "vues": [ { "vue": "fiche", "texte": "x" },
            { "vue": "carte", "elements": [ { "titre": "Le village" }, { "titre": "Sous le village" }, {} ] } ] }"#;
        std::fs::write(depot.join("depot.json"), json).unwrap();
        let biblio = bibliotheque::lire(racine.path());
        let profil = racine.path().join("profil");
        let demander = |ligne: &str| {
            let mut mots = ligne
                .split('/')
                .map(|mot| Some(mot.to_string()).filter(|mot| !mot.is_empty()));
            let mut mot = || mots.next().flatten();
            let voulu = AMontrer {
                sujet: mot(),
                vue: mot(),
                element: mot(),
            };
            montrer(&biblio, &voulu, &profil, Duration::ZERO)
        };
        let attend = |vue: Genre, rang| {
            let demande = Demande::Vue(AVoir {
                sujet: "la-cabane".into(),
                vue,
                rang,
            });
            assert_eq!(programme::prendre_la_demande(&profil), Some(demande));
        };
        let dit = demander("la cabane/carte/Le village").unwrap();
        assert!(
            dit.contains("it will go there: “La cabane”, view Map, “Le village”."),
            "{dit}"
        );
        attend(Genre::Carte, Some(0));
        demander("La Cabane/Carte/sous").unwrap();
        attend(Genre::Carte, Some(1));
        demander("la-cabane/carte/3").unwrap();
        attend(Genre::Carte, Some(2));
        demander("la cabane").unwrap();
        attend(Genre::Fiche, None);
        for (ligne, erreur) in [
            (
                "cabane",
                "No subject is called “cabane”. There is “La cabane”.",
            ),
            (
                "la cabane/film",
                "“La cabane” does not have this view. There is “carte” and “fiche”.",
            ),
            (
                "la cabane/carte/village",
                "“village”. There is “Le village”, “Sous le village” and “Map 3”.",
            ),
            ("la cabane/carte/4", "“4”."),
        ] {
            let dit = demander(ligne).unwrap_err();
            assert!(dit.contains(erreur), "{dit}");
        }
        assert_eq!(programme::prendre_la_demande(&profil), None);
        assert!(
            demander("")
                .unwrap()
                .ends_with("- La cabane: carte (3), fiche")
        );
    }

    #[test]
    fn la_skill_se_pose_ou_chaque_agent_la_cherche() {
        let projet = tempfile::tempdir().unwrap();
        let dit = faire(&Commande::Skill(projet.path().into()), Path::new("")).unwrap();
        assert!(dit.contains("for a new project"), "{dit}");
        for dossier in [".claude/skills/calque", ".agents/skills/calque"] {
            let skill = projet.path().join(dossier);
            // Avec les barres de ce système.
            let ici = PathBuf::from_iter(skill.join("SKILL.md").components());
            assert!(dit.contains(&ici.display().to_string()), "{dit}");
            let texte = std::fs::read_to_string(skill.join("SKILL.md")).unwrap();
            assert!(texte.starts_with("---\nname: calque\n"));
            for (nom, contenu) in document::FICHIERS {
                let pose = std::fs::read(skill.join("document").join(nom)).unwrap();
                assert_eq!(pose, contenu);
            }
        }
        // On arrive à chacun de ses fichiers en suivant un lien, et chaque lien mène à l'un d'eux.
        let skill = projet.path().join(".agents/skills/calque");
        let liens: Vec<&str> = SKILL
            .iter()
            .flat_map(|(_, texte)| texte.split("](").skip(1))
            .map(|suite| suite.split(')').next().unwrap())
            .collect();
        for (nom, _) in SKILL.iter().skip(1) {
            assert!(liens.contains(nom), "rien ne mène à {nom}");
        }
        for lien in liens {
            assert!(skill.join(lien).is_file(), "{lien} n'est pas posé");
        }
        std::fs::write(projet.path().join(FICHE), "# Le jeu").unwrap();
        let dit = faire(&Commande::Skill(projet.path().into()), Path::new("")).unwrap();
        assert!(dit.contains("already written"), "{dit}");
        let ailleurs = projet.path().join("skills");
        std::fs::create_dir(&ailleurs).unwrap();
        faire(&Commande::Skill(ailleurs.clone()), Path::new("")).unwrap();
        assert!(ailleurs.join("calque/jeu.md").is_file());
        assert!(faire(&Commande::Skill(projet.path().join("rien")), Path::new("")).is_err());
    }

    #[test]
    fn les_exemples_de_la_skill_se_lisent() {
        let exemples: Vec<&str> = SKILL
            .iter()
            .flat_map(|(_, texte)| texte.split("```json\n").skip(1))
            .map(|suite| suite.split("```").next().unwrap())
            .collect();
        assert!(exemples.len() > 10, "{} exemples", exemples.len());
        for exemple in exemples {
            let mut json: Value = serde_json::from_str(exemple)
                .unwrap_or_else(|erreur| panic!("{erreur} dans :\n{exemple}"));
            if json.get("vues").is_none() {
                json =
                    serde_json::json!({ "sujet": "Les combats", "fil": "Règles", "vues": [json] });
            }
            let (_, problemes) = Depot::lire(&json.to_string()).unwrap();
            assert_eq!(problemes, Vec::<String>::new(), "{exemple}");
            let mut examen = Examen::default();
            examen.champs_inconnus(&json);
            assert_eq!(examen.remarques, Vec::<String>::new(), "{exemple}");
        }
    }

    #[test]
    fn le_message_du_readme_est_celui_de_calque() {
        let mots = |texte: &str| texte.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(mots(include_str!("../../../../README.md")).contains(&mots(MESSAGE)));
    }

    #[test]
    fn chaque_commande_est_dans_la_skill() {
        for (commande, _) in COMMANDES {
            let mot = commande.split(' ').next().unwrap();
            assert!(SKILL[0].1.contains(&format!("`{mot}")), "{mot}");
        }
    }

    /// Les mots entre guillemets de chaque `class="…"` d'un texte.
    fn classes(texte: &str) -> impl Iterator<Item = &str> {
        texte
            .split("class=\"")
            .skip(1)
            .flat_map(|suite| suite.split('"').next().unwrap().split_whitespace())
    }

    #[test]
    fn la_skill_ne_nomme_que_des_pieces_du_style() {
        let texte = |nom: &str| SKILL.iter().find(|(autre, _)| *autre == nom).unwrap().1;
        let style: String = document::FICHIERS[..2]
            .iter()
            .map(|(_, contenu)| std::str::from_utf8(contenu).unwrap())
            .collect();
        let connue = |classe: &str| {
            style
                .match_indices(&format!(".{classe}"))
                .any(|(ou, trouve)| {
                    let apres = style[ou + trouve.len()..].chars().next();
                    !apres.is_some_and(|lettre| lettre.is_alphanumeric() || "-_".contains(lettre))
                })
        };
        let exemples: Vec<&str> = texte("document.md")
            .split("```html\n")
            .skip(1)
            .map(|suite| suite.split("```").next().unwrap())
            .chain([texte("document/modele.html")])
            .collect();
        assert!(exemples.len() > 5, "{} exemples", exemples.len());
        for classe in exemples.iter().flat_map(|exemple| classes(exemple)) {
            assert!(connue(classe), "« {classe} » n'est pas dans le style");
        }
        // Et le modèle demande bien le style, là où Calque le pose.
        let modele = preparer(
            "{}",
            &[("page.html", texte("document/modele.html").as_bytes())],
        );
        let ici = modele.path().join("calque");
        assert_eq!(document::dossier(modele.path(), "page.html"), Some(ici));
    }

    #[test]
    fn un_document_se_depose_avec_son_style() {
        let livrables = tempfile::tempdir().unwrap();
        let source = preparer(
            r#"{ "sujet": "Les combats", "fil": "Règles", "chantier": "Bien viser", "change": "Le bilan.", "a_regarder": "Le titre.",
                 "vues": [ { "vue": "page", "elements": [
                    { "titre": "Le bilan", "fichier": "bilan/page.html" }, { "titre": "Un essai", "fichier": "essai.html" } ] } ] }"#,
            &[
                (
                    "bilan/page.html",
                    br#"<link rel="stylesheet" href="calque/document.css">"#.as_slice(),
                ),
                ("essai.html", b"<canvas></canvas>".as_slice()),
            ],
        );
        let dit = faire(&Commande::Deposer(source.path().into()), livrables.path()).unwrap();
        assert!(
            dit.contains("without the document style: “essai.html”."),
            "{dit}"
        );
        let biblio = bibliotheque::lire(livrables.path());
        let range = &biblio.sujets[0].depots[0];
        assert!(range.chemin("bilan/calque/document.css").is_file());
        assert!(!range.chemin("calque").exists());
        assert!(
            !source.path().join("bilan/calque").exists(),
            "le dossier de l'agent reste le sien"
        );
    }
}
