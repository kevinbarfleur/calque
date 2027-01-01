//! Le format des dépôts : ce qu'un fil livre, décrit par un fichier `depot.json`.
//!
//! Un dépôt est un dossier. Le fichier `depot.json` dit de quoi il parle, qui le livre, ce qui a
//! changé, et quelles vues il apporte : un niveau à jouer, une carte, des dessins, une fiche…
//! Chaque vue est une liste d'éléments ; avec un seul élément, on peut l'écrire directement dans la
//! vue. Le format complet, avec des exemples, est dans `skill/depot.md`.
//!
//! Une vue que cette version ne connaît pas, ou mal écrite, n'empêche pas de lire les autres : elle
//! devient un problème, montré à côté du dépôt.

use serde::{Deserialize, Deserializer, Serialize};
use ui::IconName;

/// Le nom du fichier qui fait d'un dossier un dépôt.
pub const FICHIER: &str = "depot.json";

/// Les sortes de vues, dans l'ordre du bouton en haut de la fenêtre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Genre {
    /// Un niveau, joué dans la fenêtre.
    Jouer,
    /// Des plans vus de haut, avec leur échelle et leurs lieux.
    Carte,
    /// Des images : parcours, coupes, croquis.
    Dessins,
    /// Un texte en Markdown.
    Fiche,
    /// Une page web.
    Page,
    Film,
    Musique,
    /// Un programme qui s'ouvre dans sa propre fenêtre.
    Programme,
}

impl Genre {
    pub const TOUS: [Self; 8] = [
        Self::Jouer,
        Self::Carte,
        Self::Dessins,
        Self::Fiche,
        Self::Page,
        Self::Film,
        Self::Musique,
        Self::Programme,
    ];

    /// Son nom dans les fichiers.
    pub fn cle(self) -> &'static str {
        match self {
            Self::Jouer => "jouer",
            Self::Carte => "carte",
            Self::Dessins => "dessins",
            Self::Fiche => "fiche",
            Self::Page => "page",
            Self::Film => "film",
            Self::Musique => "musique",
            Self::Programme => "programme",
        }
    }

    /// Son nom sur le bouton.
    pub fn nom(self) -> &'static str {
        match self {
            Self::Jouer => "Play",
            Self::Carte => "Map",
            Self::Dessins => "Drawings",
            Self::Fiche => "Text",
            Self::Page => "Page",
            Self::Film => "Film",
            Self::Musique => "Music",
            Self::Programme => "Program",
        }
    }

    pub fn icone(self) -> IconName {
        match self {
            Self::Jouer => IconName::Gamepad2,
            Self::Carte => IconName::Map,
            Self::Dessins => IconName::Images,
            Self::Fiche => IconName::FileText,
            Self::Page => IconName::Globe,
            Self::Film => IconName::Film,
            Self::Musique => IconName::Music,
            Self::Programme => IconName::AppWindow,
        }
    }

    pub fn depuis(cle: &str) -> Option<Self> {
        Self::TOUS.into_iter().find(|genre| genre.cle() == cle)
    }

    /// Ce genre montre une image sur laquelle on se déplace.
    pub fn est_une_image(self) -> bool {
        matches!(self, Self::Carte | Self::Dessins)
    }
}

/// L'échelle d'un plan : la position d'un pixel connu, et ce que vaut un pixel.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Repere {
    /// Un pixel du plan, compté depuis le coin en haut à gauche.
    pub pixel: [f64; 2],
    /// Où il est dans le niveau, en mètres : x, z. Pour un jeu en 2D, dans ses unités : x, y.
    pub metres: [f64; 2],
    /// Les mètres parcourus en allant d'un pixel vers la droite, puis d'un pixel vers le bas.
    pub pas: [f64; 2],
}

impl Repere {
    /// Le pixel d'un endroit du niveau. `None` si l'échelle est nulle.
    pub fn vers_pixel(&self, x: f64, z: f64) -> Option<[f64; 2]> {
        if self.pas[0] == 0. || self.pas[1] == 0. {
            return None;
        }
        Some([
            self.pixel[0] + (x - self.metres[0]) / self.pas[0],
            self.pixel[1] + (z - self.metres[1]) / self.pas[1],
        ])
    }

    /// L'endroit du niveau que montre un pixel : x, z.
    pub fn vers_metres(&self, [colonne, ligne]: [f64; 2]) -> [f64; 2] {
        [
            self.metres[0] + (colonne - self.pixel[0]) * self.pas[0],
            self.metres[1] + (ligne - self.pixel[1]) * self.pas[1],
        ]
    }

    /// L'échelle peut servir : aucun pas n'est nul.
    pub fn est_bon(&self) -> bool {
        self.pas.iter().all(|pas| pas.is_finite() && *pas != 0.)
    }
}

/// Un lieu posé sur un plan, en mètres du niveau ou en pixels de l'image. Donné en x et y seulement,
/// c'est celui d'un jeu en 2D.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Lieu {
    pub nom: String,
    pub texte: String,
    /// Ce qu'il est : « Combat », « Coffre »… Les lieux d'une même sorte ont la même couleur, et se
    /// cachent ensemble.
    pub sorte: String,
    pub x: Option<f64>,
    /// La hauteur. En 2D, ce qui descend sur le plan.
    pub y: Option<f64>,
    pub z: Option<f64>,
    pub pixel: Option<[f64; 2]>,
}

impl Lieu {
    /// Où il se pose sur l'image.
    pub fn sur_image(&self, repere: Option<&Repere>) -> Option<[f64; 2]> {
        let [x, bas] = [self.x, self.en_2d().or(self.z)];
        self.pixel.or_else(|| repere?.vers_pixel(x?, bas?))
    }

    /// Son `y`, si c'est un lieu d'un jeu en 2D.
    fn en_2d(&self) -> Option<f64> {
        self.y
            .filter(|_| self.x.is_some() && self.z.is_none() && self.pixel.is_none())
    }

    /// Sa hauteur, s'il en a une.
    pub fn hauteur(&self) -> Option<f64> {
        self.y.filter(|_| self.en_2d().is_none())
    }

    /// Où il est dans le niveau : x, y, z. Sans hauteur, il est au sol de son étage. Un jeu en 2D n'a
    /// pas de hauteur du tout : son `y` est rangé en z, comme la place du joueur (`lien::Position`).
    pub fn dans_le_niveau(&self, etage: &Element) -> Option<[f64; 3]> {
        if let Some(y) = self.en_2d() {
            return Some([self.x?, 0., y]);
        }
        let [x, z] = match (self.x, self.z) {
            (Some(x), Some(z)) => [x, z],
            _ => etage.repere.as_ref()?.vers_metres(self.pixel?),
        };
        let y = self.y.or_else(|| etage.hauteurs.map(|[bas, _]| bas))?;
        Some([x, y, z])
    }
}

/// Une sorte de lieux et sa couleur, `#rrggbb`. Sans couleur, Calque en choisit une.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Sorte {
    pub nom: String,
    pub couleur: Option<String>,
}

/// Une chose à regarder ou à essayer. Selon la vue, seuls certains champs servent.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Element {
    pub titre: String,
    pub texte: String,
    /// Un chemin dans le dossier du dépôt.
    pub fichier: Option<String>,
    /// Une adresse en ligne, pour une page.
    pub adresse: Option<String>,
    pub repere: Option<Repere>,
    /// Entre quelles hauteurs se trouve cet étage, en mètres.
    pub hauteurs: Option<[f64; 2]>,
    /// L'élément montré à l'ouverture. Sinon, c'est le premier de la liste.
    pub en_premier: bool,
    pub lieux: Vec<Lieu>,
    /// Les sortes de lieux, dans l'ordre de la légende. Facultatif.
    pub sortes: Vec<Sorte>,
    /// Le programme à lancer : dans le dossier du dépôt, ou ailleurs sur l'ordinateur. S'il y en a
    /// plusieurs, le premier qui existe est lancé.
    #[serde(deserialize_with = "un_ou_plusieurs")]
    pub programme: Vec<String>,
    /// Avec l'éditeur Godot comme programme : le dossier du projet.
    pub projet: Option<String>,
    /// Ses arguments, comme sur une ligne de commande.
    pub arguments: Vec<String>,
    /// Une image montrée avant de jouer.
    pub affiche: Option<String>,
}

/// Une vue d'un dépôt.
#[derive(Clone, Debug, PartialEq)]
pub struct Vue {
    pub genre: Genre,
    pub elements: Vec<Element>,
}

/// Le paquet dans lequel les fichiers du dépôt sont arrivés : un zip coupé en morceaux,
/// `paquet.zip.001`, `paquet.zip.002`…
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Paquet {
    pub morceaux: u32,
    /// La taille du zip, puis celle de ce qu'il contient.
    pub octets: u64,
    pub deplie: u64,
}

/// Un dépôt, comme son fichier le décrit.
#[derive(Clone, Debug, PartialEq)]
pub struct Depot {
    pub sujet: String,
    pub fil: String,
    pub date: Option<String>,
    pub titre: String,
    pub change: String,
    pub a_regarder: Vec<String>,
    /// Le dossier de la liste où ranger le sujet. Vide, il n'en demande aucun.
    pub dossier: String,
    /// Le but que sert ce sujet, avec d'autres (`chantiers`). Vide, il n'en nomme aucun.
    pub chantier: String,
    /// Les sujets que cette livraison rend périmés : ils partent dans les archives.
    pub remplace: Vec<String>,
    /// L'image qui le montre sur l'accueil. Sans elle, Calque en cherche une dans ce qu'il apporte.
    pub image: Option<String>,
    pub vues: Vec<Vue>,
    /// La vue écrite en premier : c'est elle qui s'ouvre.
    pub premiere: Option<Genre>,
    /// Absent quand les fichiers ont été posés directement dans le dossier.
    pub paquet: Option<Paquet>,
}

#[derive(Deserialize)]
struct DepotBrut {
    sujet: String,
    fil: String,
    #[serde(default)]
    date: Option<String>,
    #[serde(default)]
    titre: String,
    #[serde(default)]
    change: String,
    #[serde(default, deserialize_with = "un_ou_plusieurs")]
    a_regarder: Vec<String>,
    #[serde(default)]
    dossier: String,
    #[serde(default)]
    chantier: String,
    #[serde(default, deserialize_with = "un_ou_plusieurs")]
    remplace: Vec<String>,
    #[serde(default)]
    image: Option<String>,
    #[serde(default)]
    vues: Vec<serde_json::Value>,
    #[serde(default)]
    paquet: Option<Paquet>,
}

#[derive(Deserialize)]
struct VueBrute {
    #[serde(default)]
    elements: Option<Vec<Element>>,
    #[serde(flatten)]
    seul: Element,
}

impl Depot {
    /// Lit un `depot.json`. Rend aussi ce qui n'a pas pu être lu dans ses vues.
    pub fn lire(texte: &str) -> Result<(Self, Vec<String>), String> {
        // Un fichier écrit sous Windows peut commencer par une marque d'ordre des octets.
        let texte = texte.trim_start_matches('\u{feff}');
        let brut: DepotBrut =
            serde_json::from_str(texte).map_err(|erreur| format!("{FICHIER}: {erreur}"))?;
        let mut problemes = Vec::new();
        let mut vues: Vec<Vue> = Vec::new();
        for valeur in brut.vues {
            match lire_vue(valeur) {
                Ok(vue) => match vues.iter_mut().find(|autre| autre.genre == vue.genre) {
                    Some(autre) => autre.elements.extend(vue.elements),
                    None => vues.push(vue),
                },
                Err(probleme) => problemes.push(probleme),
            }
        }
        let premiere = vues.first().map(|vue| vue.genre);
        vues.sort_by_key(|vue| vue.genre);
        Ok((
            Self {
                sujet: brut.sujet.trim().to_string(),
                fil: brut.fil.trim().to_string(),
                date: brut.date,
                titre: brut.titre.trim().to_string(),
                change: brut.change.trim().to_string(),
                a_regarder: brut.a_regarder,
                dossier: brut.dossier.trim().to_string(),
                chantier: brut.chantier.trim().to_string(),
                remplace: brut.remplace,
                image: (brut.image.map(|image| image.trim().to_string()))
                    .filter(|image| !image.is_empty()),
                vues,
                premiere,
                paquet: brut.paquet,
            },
            problemes,
        ))
    }
}

fn lire_vue(valeur: serde_json::Value) -> Result<Vue, String> {
    let nom = valeur
        .get("vue")
        .and_then(|nom| nom.as_str())
        .unwrap_or_default()
        .to_string();
    let genre = Genre::depuis(&nom).ok_or_else(|| match nom.as_str() {
        "" => "a view does not say its kind (“vue”)".to_string(),
        nom => format!("this version of Calque does not know the view “{nom}”"),
    })?;
    let brute: VueBrute = serde_json::from_value(valeur)
        .map_err(|erreur| format!("the view “{nom}” is badly written: {erreur}"))?;
    let elements = match brute.elements {
        Some(elements) => elements,
        None => vec![brute.seul],
    };
    if elements.is_empty() {
        return Err(format!("the view “{nom}” is empty"));
    }
    Ok(Vue { genre, elements })
}

/// Un texte seul ou une liste de textes.
fn un_ou_plusieurs<'de, D: Deserializer<'de>>(lecteur: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Forme {
        Un(String),
        Plusieurs(Vec<String>),
    }
    Ok(match Forme::deserialize(lecteur)? {
        Forme::Un(texte) if texte.trim().is_empty() => Vec::new(),
        Forme::Un(texte) => vec![texte],
        Forme::Plusieurs(textes) => textes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXEMPLE: &str = r#"{
        "sujet": "Aubépine",
        "fil": "World",
        "date": "2026-12-24T22:10:00Z",
        "titre": "Le départ à l'auberge",
        "change": "Le trajet passe par la cour.",
        "a_regarder": "La hauteur de la falaise.",
        "vues": [
            { "vue": "fiche", "fichier": "fiche.md" },
            { "vue": "carte", "elements": [
                { "titre": "Rez-de-chaussée", "fichier": "plan-0.png",
                  "repere": { "pixel": [100, 200], "metres": [10, -5], "pas": [0.05, 0.05] },
                  "lieux": [ { "nom": "La cuisine", "x": 12, "y": 0, "z": -4 },
                             { "nom": "Le puits", "pixel": [40, 50], "texte": "Il est sec." } ] } ] },
            { "vue": "jouer", "programme": "niveau.exe", "arguments": ["--", "--lieu", "aubepine"] },
            { "vue": "hologramme", "fichier": "x.holo" }
        ]
    }"#;

    #[test]
    fn un_depot_se_lit_et_ses_vues_se_rangent_dans_l_ordre_du_bouton() {
        let (depot, problemes) = Depot::lire(EXEMPLE).unwrap();
        assert_eq!(depot.sujet, "Aubépine");
        assert_eq!(depot.a_regarder, ["La hauteur de la falaise."]);
        let genres: Vec<Genre> = depot.vues.iter().map(|vue| vue.genre).collect();
        assert_eq!(genres, [Genre::Jouer, Genre::Carte, Genre::Fiche]);
        assert_eq!(depot.premiere, Some(Genre::Fiche), "la première écrite");
        assert_eq!(depot.vues[0].elements[0].programme, ["niveau.exe"]);
        assert_eq!(
            depot.vues[2].elements[0].fichier.as_deref(),
            Some("fiche.md")
        );
        assert_eq!(
            problemes.len(),
            1,
            "une vue inconnue n'empêche pas de lire les autres"
        );
        assert!(problemes[0].contains("hologramme"));
    }

    #[test]
    fn un_lieu_se_pose_en_metres_ou_en_pixels() {
        let (depot, _) = Depot::lire(EXEMPLE).unwrap();
        let plan = &depot.vues[1].elements[0];
        let repere = plan.repere.unwrap();
        let cuisine = plan.lieux[0].sur_image(Some(&repere)).unwrap();
        assert!((cuisine[0] - 140.).abs() < 1e-6 && (cuisine[1] - 220.).abs() < 1e-6);
        assert_eq!(plan.lieux[1].sur_image(None), Some([40., 50.]));
        assert_eq!(
            plan.lieux[0].sur_image(None),
            None,
            "sans échelle, des mètres ne se posent pas"
        );
        assert_eq!(repere.vers_metres(cuisine), [12., -4.]);
    }

    #[test]
    fn un_lieu_se_retrouve_dans_le_niveau() {
        let etage: Element = serde_json::from_str(
            r#"{ "hauteurs": [24.3, 33],
                 "repere": { "pixel": [100, 200], "metres": [10, -5], "pas": [0.05, 0.05] },
                 "lieux": [ { "nom": "a", "x": 1, "y": 25, "z": 2 }, { "nom": "b", "pixel": [140, 220] },
                            { "nom": "c" } ] }"#,
        )
        .unwrap();
        let ou = |rang: usize| etage.lieux[rang].dans_le_niveau(&etage);
        assert_eq!(ou(0), Some([1., 25., 2.]));
        assert_eq!(ou(1), Some([12., 24.3, -4.]));
        assert_eq!(ou(2), None);
        assert_eq!(etage.lieux[0].hauteur(), Some(25.));
    }

    #[test]
    fn un_lieu_d_un_jeu_en_2d_n_a_pas_de_hauteur() {
        let plan: Element = serde_json::from_str(
            r#"{ "repere": { "pixel": [0, 0], "metres": [-100, 0], "pas": [2, 2] },
                 "lieux": [ { "nom": "Le marchand", "x": 300, "y": 80 },
                            { "nom": "Le camp", "x": 1, "y": 25, "pixel": [40, 50] } ] }"#,
        )
        .unwrap();
        let [marchand, camp] = [&plan.lieux[0], &plan.lieux[1]];
        assert_eq!(
            marchand.sur_image(plan.repere.as_ref()),
            Some([200., 40.]),
            "y descend sur le plan"
        );
        assert_eq!(marchand.dans_le_niveau(&plan), Some([300., 0., 80.]));
        assert_eq!(marchand.hauteur(), None);
        // Un pixel et un y : c'est un lieu d'un niveau en 3D, avec sa hauteur.
        assert_eq!(camp.sur_image(plan.repere.as_ref()), Some([40., 50.]));
        assert_eq!(camp.hauteur(), Some(25.));
        assert_eq!(camp.dans_le_niveau(&plan), Some([-20., 25., 100.]));
    }

    #[test]
    fn un_fichier_abime_dit_pourquoi() {
        assert!(Depot::lire("{").unwrap_err().contains("depot.json"));
        assert!(
            Depot::lire(r#"{"fil":"World"}"#)
                .unwrap_err()
                .contains("sujet")
        );
        let (depot, problemes) =
            Depot::lire(r#"{"sujet":"A","fil":"B","vues":[{"vue":"dessins","elements":[]}]}"#)
                .unwrap();
        assert!(depot.vues.is_empty());
        assert_eq!(problemes, ["the view “dessins” is empty"]);
    }

    #[test]
    fn chaque_genre_se_retrouve_par_sa_cle() {
        for genre in Genre::TOUS {
            assert_eq!(Genre::depuis(genre.cle()), Some(genre));
        }
        assert_eq!(Genre::depuis("board"), None);
    }
}
