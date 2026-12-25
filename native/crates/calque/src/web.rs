//! Les pages, les films et la musique, montrés dans la fenêtre.
//!
//! C'est le moteur de pages de Windows qui les affiche (WebView2, celui d'Edge : il est déjà sur
//! l'ordinateur). Il vit dans sa propre fenêtre, posée sur la zone du centre comme le niveau, et sur
//! son propre fil d'exécution : une page lourde ne ralentit pas Calque.
//!
//! Une page ne voit que le dossier de son dépôt. Ses liens vers le reste du monde s'ouvrent dans le
//! navigateur.

use crate::depot::Genre;
use crate::raccourcis::Raccourci;
use live::ScreenRect;
use std::path::PathBuf;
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

/// Ce que Calque demande au moteur.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Debug)]
enum Ordre {
    /// L'adresse à ouvrir, avec le nom sous lequel elle voit son dossier s'il lui en faut un.
    Aller {
        adresse: String,
        hote: Option<(String, PathBuf)>,
        fond: u32,
    },
    Recharger,
    Poser(ScreenRect),
    Montrer(bool),
    Fermer,
}

pub struct Web {
    moteur: Moteur,
    /// De quoi avoir un moteur neuf.
    demarrer: Box<dyn Fn() -> Moteur>,
    contenu: Option<(Contenu, Teintes)>,
    zone: Option<ScreenRect>,
    montre: bool,
    /// Combien de fois le lecteur a été ouvert : deux films de suite sont deux pages.
    lectures: u32,
}

impl Web {
    /// Prépare le moteur. Sa fenêtre appartient à celle de Calque : elle reste au-dessus d'elle, et se
    /// range avec elle. `sur_raccourci` est appelé quand la page a le clavier.
    pub fn ouvrir(
        proprietaire: isize,
        muet: bool,
        sur_raccourci: impl Fn(Raccourci) + Send + Sync + 'static,
    ) -> Self {
        let sur_raccourci = Arc::new(sur_raccourci);
        let demarrer = move || {
            let sur_raccourci = sur_raccourci.clone();
            Moteur::demarrer(
                proprietaire,
                crate::reglages::dossier().join("web"),
                muet,
                move |raccourci| sur_raccourci(raccourci),
            )
        };
        Self {
            moteur: demarrer(),
            demarrer: Box::new(demarrer),
            contenu: None,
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
        let deja = self.contenu.as_ref().is_some_and(|(montre, avec)| {
            // Une page a ses propres couleurs ; le lecteur suit celles de Calque.
            montre == contenu && (*avec == teintes || contenu.genre == Genre::Page)
        });
        if deja {
            return;
        }
        self.moteur.recommencer();
        let (adresse, hote) = if contenu.genre == Genre::Page {
            let hote = nom_d_hote(&contenu.dossier);
            let adresse = format!("https://{hote}/{}", chemin_d_adresse(&contenu.fichier));
            (adresse, Some((hote, contenu.dossier.clone())))
        } else {
            self.lectures += 1;
            match ouvrir_le_lecteur(contenu, teintes, self.lectures) {
                Ok(adresse) => (adresse, None),
                Err(erreur) => {
                    self.contenu = Some((contenu.clone(), teintes));
                    self.moteur
                        .rater(format!("le lecteur ne s'est pas écrit : {erreur}"));
                    return;
                }
            }
        };
        log::info!("page : {}", adresse.split('#').next().unwrap_or_default());
        self.contenu = Some((contenu.clone(), teintes));
        self.moteur.ordonner(Ordre::Aller {
            adresse,
            hote,
            fond: teintes.fond,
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

/// Le nom sous lequel une page voit le dossier de son dépôt. Chaque dépôt a le sien : ce qu'une page
/// retient d'une visite à l'autre ne se mélange pas avec une autre. La fin en `.example` est réservée
/// à cet usage et n'existe pas sur internet.
fn nom_d_hote(dossier: &std::path::Path) -> String {
    let nom = |chemin: Option<&std::path::Path>| {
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
    use std::path::Path;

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
