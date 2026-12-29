//! Les pages, les films et la musique, montrés dans la fenêtre.
//!
//! C'est le moteur de pages de Windows qui les affiche (WebView2, celui d'Edge : il est déjà sur
//! l'ordinateur). Il vit dans sa propre fenêtre, posée sur la zone du centre comme le niveau, et sur
//! son propre fil d'exécution : une page lourde ne ralentit pas Calque.
//!
//! Une page ne voit que le dossier de son dépôt. Ses liens vers le reste du monde s'ouvrent dans le
//! navigateur. Une page faite avec le style commun (`document`) peut poser des questions : elle dit à
//! Calque ce qu'on lui répond, et Calque le lui rend quand on y revient.

use crate::depot::Genre;
use crate::document;
use crate::raccourcis::Raccourci;
use crate::retours::{Bloc, Reponse};
use live::ScreenRect;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows::Moteur;

#[cfg(not(windows))]
mod ailleurs;
#[cfg(not(windows))]
use ailleurs::Moteur;

/// Ce qui est montré : un fichier d'un dépôt.
#[derive(Clone, Debug, PartialEq)]
pub struct Contenu {
    pub genre: Genre,
    /// Le dossier du dépôt.
    pub dossier: PathBuf,
    /// Un chemin dans ce dossier.
    pub fichier: String,
    pub titre: String,
    pub texte: String,
}

/// Les couleurs du lecteur, et du fond le temps que la page arrive : `0xrrggbb`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Teintes {
    pub fond: u32,
    pub texte: u32,
    pub sombre: bool,
}

#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Debug, PartialEq)]
pub enum Etat {
    Ouverture,
    Pret,
    /// Cette page ne peut pas être montrée ici, et pourquoi.
    Rate(String),
    /// Aucune page ne peut l'être : il n'y a pas de moteur.
    Absent(String),
}

/// Ce que le moteur apprend à Calque.
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Evenement {
    /// Un raccourci pressé pendant que la page a le clavier.
    Raccourci(Raccourci),
    Parole(Parole),
}

/// Une page a parlé : laquelle, et ce qu'elle dit.
#[derive(Clone, Debug, PartialEq)]
pub struct Parole {
    /// Le dossier de son dépôt.
    pub dossier: PathBuf,
    /// Son fichier, dans ce dossier.
    pub page: String,
    pub dit: Dit,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "calque", rename_all = "kebab-case")]
pub enum Dit {
    /// Elle s'ouvre, et demande ce qu'on lui avait répondu.
    Lire,
    /// Tout ce qui est répondu dans la page, dans son ordre.
    Reponses { reponses: Vec<Reponse> },
    /// On veut écrire sur un de ses blocs, ou relire ce qu'on y a écrit.
    Annoter { bloc: Bloc },
}

/// Ce que Calque demande au moteur.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Debug)]
enum Ordre {
    /// L'adresse à ouvrir, et d'où vient cette page si c'est celle d'un dépôt.
    Aller {
        adresse: String,
        chez: Option<Chez>,
    },
    /// Les couleurs de Calque ont changé.
    Teinter(Teintes),
    /// Un message pour cette page, si elle est encore là.
    Dire {
        chez: Chez,
        message: String,
    },
    Recharger,
    Poser(ScreenRect),
    Montrer(bool),
    Fermer,
}

/// D'où vient une page : le dossier de son dépôt, le nom sous lequel elle le voit, et son fichier.
#[derive(Clone, Debug, PartialEq)]
struct Chez {
    nom: String,
    dossier: PathBuf,
    page: String,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Chez {
    fn de(dossier: &Path, page: &str) -> Self {
        Self {
            nom: nom_d_hote(dossier),
            dossier: dossier.to_path_buf(),
            page: page.replace('\\', "/"),
        }
    }

    fn adresse(&self) -> String {
        format!("https://{}/{}", self.nom, chemin_d_adresse(&self.page))
    }

    /// L'adresse est celle d'un fichier de ce dépôt.
    fn contient(&self, adresse: &str) -> bool {
        self.fichier(adresse).is_some()
    }

    /// Le fichier du dépôt que montre cette adresse.
    fn fichier(&self, adresse: &str) -> Option<String> {
        let chemin = adresse
            .strip_prefix("https://")?
            .strip_prefix(self.nom.as_str())?
            .strip_prefix('/')?;
        chemin_de_l_adresse(chemin.split(['?', '#']).next()?)
    }

    /// Ce qu'une page vient de dire, si elle est de ce dépôt et si Calque la comprend.
    fn entendre(&self, adresse: &str, message: &str) -> Option<Parole> {
        let page = self.fichier(adresse)?;
        if message.len() > MESSAGE_MAX {
            log::warn!("page: {page} talks too much ({} bytes)", message.len());
            return None;
        }
        // Une page a le droit de parler d'autre chose : ce n'est pas une erreur.
        let dit = serde_json::from_str(message).ok()?;
        Some(Parole {
            dossier: self.dossier.clone(),
            page,
            dit,
        })
    }

    /// Remet à côté de la page le style que Calque lui prête. Sans lui, elle s'affiche quand même.
    fn poser_le_style(&self) {
        if let Err(erreur) = document::poser(&self.dossier, &self.page) {
            log::warn!("page: the style could not be put in place: {erreur}");
        }
    }
}

/// Une page qui en dit plus que cela ne répond pas à des questions.
const MESSAGE_MAX: usize = 1 << 20;

pub struct Web {
    moteur: Moteur,
    /// De quoi avoir un moteur neuf.
    demarrer: Box<dyn Fn() -> Moteur>,
    contenu: Option<(Contenu, Teintes)>,
    /// Les dernières couleurs données au moteur.
    teintes: Option<Teintes>,
    zone: Option<ScreenRect>,
    montre: bool,
    /// Combien de fois le lecteur a été ouvert : deux films de suite sont deux pages.
    lectures: u32,
}

impl Web {
    /// Prépare le moteur. Sa fenêtre appartient à celle de Calque : elle reste au-dessus d'elle, et se
    /// range avec elle. `prevenir` est appelé de son fil d'exécution.
    pub fn ouvrir(
        proprietaire: isize,
        muet: bool,
        prevenir: impl Fn(Evenement) + Send + Sync + 'static,
    ) -> Self {
        let prevenir = Arc::new(prevenir);
        let demarrer = move || {
            let prevenir = prevenir.clone();
            Moteur::demarrer(
                proprietaire,
                crate::reglages::dossier().join("web"),
                muet,
                move |evenement| prevenir(evenement),
            )
        };
        Self {
            moteur: demarrer(),
            demarrer: Box::new(demarrer),
            contenu: None,
            teintes: None,
            zone: None,
            montre: false,
            lectures: 0,
        }
    }

    pub fn etat(&self) -> Etat {
        self.moteur.etat()
    }

    /// Montre un fichier. Ne recharge rien si c'est déjà lui.
    pub fn aller(&mut self, contenu: &Contenu, teintes: Teintes) {
        if self.teintes.replace(teintes) != Some(teintes) {
            self.moteur.ordonner(Ordre::Teinter(teintes));
        }
        let deja = self.contenu.as_ref().is_some_and(|(montre, avec)| {
            // Une page passe d'elle-même du clair au sombre ; le lecteur s'écrit dans ses couleurs.
            montre == contenu && (*avec == teintes || contenu.genre == Genre::Page)
        });
        if deja {
            return;
        }
        self.moteur.recommencer();
        let (adresse, chez) = if contenu.genre == Genre::Page {
            let chez = Chez::de(&contenu.dossier, &contenu.fichier);
            (chez.adresse(), Some(chez))
        } else {
            self.lectures += 1;
            match ouvrir_le_lecteur(contenu, teintes, self.lectures) {
                Ok(adresse) => (adresse, None),
                Err(erreur) => {
                    self.contenu = Some((contenu.clone(), teintes));
                    self.moteur
                        .rater(format!("the player could not be written: {erreur}"));
                    return;
                }
            }
        };
        log::info!("page: {}", adresse.split('#').next().unwrap_or_default());
        self.contenu = Some((contenu.clone(), teintes));
        self.moteur.ordonner(Ordre::Aller { adresse, chez });
    }

    /// Dit à une page ce qu'on lui a répondu, si c'est elle qui est montrée.
    pub fn rappeler(&self, dossier: &Path, page: &str, reponses: &[&Reponse]) {
        self.dire(dossier, page, rappel(reponses));
    }

    /// Montre dans la page les blocs annotés, chacun avec son numéro. `ici` est celui qu'on est en train
    /// d'écrire.
    pub fn numeroter(&self, dossier: &Path, page: &str, blocs: &[(usize, &Bloc)], ici: &str) {
        self.dire(dossier, page, numeros(blocs, ici));
    }

    /// Fait défiler la page jusqu'à un bloc, ou jusqu'à une question.
    pub fn viser(&self, dossier: &Path, page: &str, cible: &Cible) {
        self.dire(dossier, page, cible.message());
    }

    fn dire(&self, dossier: &Path, page: &str, message: String) {
        self.moteur.ordonner(Ordre::Dire {
            chez: Chez::de(dossier, page),
            message,
        });
    }

    pub fn recharger(&self) {
        self.moteur.ordonner(Ordre::Recharger);
    }

    /// Repart d'un moteur neuf, quand celui-ci s'est arrêté ou n'a pas su montrer la page. Le prochain
    /// `aller` la rouvre.
    pub fn reessayer(&mut self) {
        self.moteur.ordonner(Ordre::Fermer);
        self.moteur = (self.demarrer)();
        self.contenu = None;
        self.teintes = None;
        self.zone = None;
        self.montre = false;
    }

    /// Pose la page exactement sur sa zone, et la montre.
    pub fn poser(&mut self, zone: ScreenRect) {
        if self.zone != Some(zone) {
            self.zone = Some(zone);
            self.moteur.ordonner(Ordre::Poser(zone));
        }
        if !self.montre {
            self.montre = true;
            self.moteur.ordonner(Ordre::Montrer(true));
        }
    }

    /// Où en est le film ou le morceau montré, en secondes.
    pub fn moment(&self) -> Option<f64> {
        let (contenu, _) = self.contenu.as_ref()?;
        let se_joue = matches!(contenu.genre, Genre::Film | Genre::Musique);
        (self.montre && se_joue && self.etat() == Etat::Pret).then(|| self.moteur.moment())
    }

    /// Range la page sans la fermer. Un film ou une musique s'arrête, et la page se tait.
    pub fn cacher(&mut self) {
        if self.montre {
            self.montre = false;
            self.moteur.ordonner(Ordre::Montrer(false));
        }
    }

    pub fn est_montre(&self) -> bool {
        self.montre
    }
}

impl Drop for Web {
    fn drop(&mut self) {
        self.moteur.ordonner(Ordre::Fermer);
    }
}

/// Le message que comprend `document.js`.
fn rappel(reponses: &[&Reponse]) -> String {
    let reponses: Vec<_> = reponses
        .iter()
        .map(|dite| serde_json::json!({ "question": dite.question, "reponse": dite.reponse }))
        .collect();
    serde_json::json!({ "calque": "reponses", "reponses": reponses }).to_string()
}

fn numeros(blocs: &[(usize, &Bloc)], ici: &str) -> String {
    let notes: Vec<_> = (blocs.iter())
        .map(|(numero, bloc)| {
            serde_json::json!({ "numero": numero, "ancre": bloc.ancre, "extrait": bloc.extrait })
        })
        .collect();
    serde_json::json!({ "calque": "notes", "notes": notes, "ici": ici }).to_string()
}

/// Un endroit d'une page où l'on veut aller.
#[derive(Clone, Debug, PartialEq)]
pub enum Cible {
    Bloc { ancre: String, extrait: String },
    Question(String),
}

impl Cible {
    fn message(&self) -> String {
        match self {
            Self::Bloc { ancre, extrait } => {
                serde_json::json!({ "calque": "aller", "ancre": ancre, "extrait": extrait })
            }
            Self::Question(question) => {
                serde_json::json!({ "calque": "aller", "question": question })
            }
        }
        .to_string()
    }
}

/// Le nom sous lequel une page voit le dossier de son dépôt. Chaque dépôt a le sien : ce qu'une page
/// retient d'une visite à l'autre ne se mélange pas avec une autre. La fin en `.example` est réservée
/// à cet usage et n'existe pas sur internet.
fn nom_d_hote(dossier: &Path) -> String {
    let nom = |chemin: Option<&Path>| {
        chemin
            .map(crate::bibliotheque::nom_de)
            .unwrap_or_default()
            .to_lowercase()
            .chars()
            .map(|lettre| {
                if lettre.is_ascii_alphanumeric() {
                    lettre
                } else {
                    '-'
                }
            })
            .take(60)
            .collect::<String>()
            .trim_matches('-')
            .to_string()
    };
    let parties = [
        nom(Some(dossier)),
        nom(dossier.parent()),
        "example".to_string(),
    ];
    let parties: Vec<String> = parties.into_iter().filter(|nom| !nom.is_empty()).collect();
    parties.join(".")
}

/// Un chemin écrit comme dans une adresse : « La Place vide.mp3 » devient « La%20Place%20vide.mp3 ».
fn chemin_d_adresse(chemin: &str) -> String {
    let mut adresse = String::new();
    for octet in chemin.replace('\\', "/").bytes() {
        match octet {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                adresse.push(octet as char);
            }
            _ => adresse.push_str(&format!("%{octet:02X}")),
        }
    }
    adresse
}

/// L'inverse : « La%20Place%20vide.mp3 » redevient « La Place vide.mp3 ».
fn chemin_de_l_adresse(adresse: &str) -> Option<String> {
    let mut octets = Vec::with_capacity(adresse.len());
    let mut reste = adresse.bytes();
    while let Some(octet) = reste.next() {
        octets.push(if octet == b'%' {
            let mut chiffre = || char::from(reste.next()?).to_digit(16);
            u8::try_from(chiffre()? * 16 + chiffre()?).ok()?
        } else {
            octet
        });
    }
    String::from_utf8(octets).ok()
}

/// Écrit la page du lecteur à côté des réglages, et rend son adresse. Elle lit le film directement
/// sur le disque : on peut avancer dedans sans attendre.
fn ouvrir_le_lecteur(contenu: &Contenu, teintes: Teintes, fois: u32) -> std::io::Result<String> {
    const LECTEUR: &str = include_str!("web/lecteur.html");
    let dossier = crate::reglages::dossier().join("web");
    std::fs::create_dir_all(&dossier)?;
    let page = dossier.join("lecteur.html");
    std::fs::write(&page, LECTEUR)?;
    let media = contenu.dossier.join(&contenu.fichier);
    let media = std::path::absolute(&media).unwrap_or(media);
    let demande = serde_json::json!({
        "film": contenu.genre == Genre::Film,
        "source": adresse_du_disque(&media.display().to_string()),
        "titre": contenu.titre,
        "texte": contenu.texte,
        "fond": format!("#{:06x}", teintes.fond),
        "encre": format!("#{:06x}", teintes.texte),
        "sombre": teintes.sombre,
    });
    Ok(format!(
        "{}?{fois}#{}",
        adresse_du_disque(&page.display().to_string()),
        chemin_d_adresse(&demande.to_string())
    ))
}

/// L'adresse d'un fichier de l'ordinateur.
fn adresse_du_disque(chemin: &str) -> String {
    // Un disque du réseau s'écrit déjà `\\serveur\partage`.
    let debut = if chemin.starts_with(r"\\") {
        "file:"
    } else {
        "file:///"
    };
    format!(
        "{debut}{}",
        chemin_d_adresse(chemin.trim_start_matches('/'))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dite(question: &str, reponse: &str) -> Reponse {
        Reponse {
            question: question.into(),
            reponse: reponse.into(),
            ..Reponse::default()
        }
    }

    #[test]
    fn une_page_dit_ce_qu_on_lui_repond() {
        let chez = Chez::de(
            Path::new("/l/combats/2026-12-24-2000-regles"),
            r"bilan\Été 1.html",
        );
        let adresse = chez.adresse();
        assert_eq!(
            adresse,
            "https://2026-12-24-2000-regles.combats.example/bilan/%C3%89t%C3%A9%201.html"
        );
        let entendre = |adresse: &str, message: &str| Some(chez.entendre(adresse, message)?.dit);
        let lire = r#"{"calque":"lire"}"#;
        let parole = chez.entendre(&format!("{adresse}?a=1#fin"), lire).unwrap();
        assert_eq!(parole.page, "bilan/Été 1.html");
        assert_eq!(parole.dossier, chez.dossier);
        assert_eq!(parole.dit, Dit::Lire);
        let repondu = r#"{"calque":"reponses","reponses":[{"question":"Quel camp ?","reponse":"Les archers\nLe géant"}]}"#;
        let reponses = vec![dite("Quel camp ?", "Les archers\nLe géant")];
        assert_eq!(
            entendre(&adresse, repondu),
            Some(Dit::Reponses { reponses })
        );
        // Ce qui n'est pas pour Calque, et ce qui vient d'ailleurs.
        assert_eq!(entendre(&adresse, r#"{"calque":"danser"}"#), None);
        assert_eq!(entendre(&adresse, "\"bonjour\""), None);
        assert_eq!(entendre("https://exemple.fr/bilan.html", lire), None);
        assert_eq!(
            entendre(
                "https://2026-12-24-2000-regles.combats.example.fr/a.html",
                lire
            ),
            None
        );
        let trop = format!(
            r#"{{"calque":"lire","bruit":"{}"}}"#,
            "a".repeat(MESSAGE_MAX)
        );
        assert_eq!(entendre(&adresse, &trop), None);
    }

    #[test]
    fn calque_rappelle_a_une_page_ce_qu_on_lui_a_repondu() {
        let message = rappel(&[&dite("Quel \"camp\" ?", "Les archers\nLe géant")]);
        let lu: serde_json::Value = serde_json::from_str(&message).unwrap();
        let attendu = serde_json::json!({
            "calque": "reponses",
            "reponses": [{ "question": "Quel \"camp\" ?", "reponse": "Les archers\nLe géant" }],
        });
        assert_eq!(lu, attendu);
    }

    #[test]
    fn une_page_dit_quel_bloc_on_annote() {
        let dit = |message: &str| serde_json::from_str::<Dit>(message);
        let bloc = Bloc {
            ancre: "#feu>p:nth-child(2)".into(),
            extrait: "Il brûle.".into(),
            section: "Le feu".into(),
            rang: 12,
            ..Bloc::default()
        };
        let message = r##"{"calque":"annoter","bloc":{"ancre":"#feu>p:nth-child(2)","extrait":"Il brûle.","section":"Le feu","rang":12}}"##;
        assert_eq!(dit(message).unwrap(), Dit::Annoter { bloc: bloc.clone() });
        // Un numéro déjà posé ne redit que son nom.
        assert!(
            dit(r##"{"calque":"annoter","bloc":{"ancre":"#feu","extrait":"Le feu"}}"##).is_ok()
        );
        let lu: serde_json::Value = serde_json::from_str(&numeros(&[(3, &bloc)], "#feu")).unwrap();
        let attendu = serde_json::json!({
            "calque": "notes",
            "notes": [{ "numero": 3, "ancre": "#feu>p:nth-child(2)", "extrait": "Il brûle." }],
            "ici": "#feu",
        });
        assert_eq!(lu, attendu);
    }

    #[test]
    fn chaque_depot_a_son_nom() {
        let nom = nom_d_hote(Path::new("/l/chanson/2026-12-19-1800-sound"));
        assert_eq!(nom, "2026-12-19-1800-sound.chanson.example");
        let accents = nom_d_hote(Path::new("/l/Été/Le dépôt"));
        assert_eq!(accents, "le-d-p-t.t.example");
    }

    #[test]
    fn un_nom_de_fichier_devient_une_adresse() {
        assert_eq!(
            chemin_d_adresse("son/La Place vide.mp3"),
            "son/La%20Place%20vide.mp3"
        );
        assert_eq!(chemin_d_adresse("été#1.html"), "%C3%A9t%C3%A9%231.html");
        for chemin in ["été#1.html", "a 100 %.html", "l'or/b+c.html"] {
            let retour = chemin_de_l_adresse(&chemin_d_adresse(chemin));
            assert_eq!(retour.as_deref(), Some(chemin));
        }
        assert_eq!(chemin_de_l_adresse("a%2"), None);
        assert_eq!(chemin_de_l_adresse("a%zz"), None);
        assert_eq!(
            adresse_du_disque(r"C:\Users\k\a b.mp4"),
            "file:///C:/Users/k/a%20b.mp4"
        );
        assert_eq!(adresse_du_disque("/tmp/a.mp4"), "file:///tmp/a.mp4");
        assert_eq!(
            adresse_du_disque(r"\\nas\films\a.mp4"),
            "file://nas/films/a.mp4"
        );
    }
}
