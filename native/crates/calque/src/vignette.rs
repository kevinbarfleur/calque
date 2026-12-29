//! L'image d'un livrable sur l'accueil : trouvée dans ce qu'il apporte, coupée et réduite hors du fil de
//! l'interface.
//!
//! Un agent peut la nommer (`image`, dans `depot.json`). Sinon, Calque prend ce qu'on verrait en l'ouvrant :
//! l'affiche d'un niveau, un dessin, l'image d'ouverture d'une page. À défaut, la plus riche image du
//! dossier. Un livrable sans aucune image n'en a pas : l'accueil dessine alors son dossier à la place.

use crate::bibliotheque::{DepotLu, Sujet, reste_dans_le_depot};
use crate::depot::{Depot, Element, Genre};
use crate::images::{self, Tailles};
use gpui_kit::App;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// La forme de toutes les images de l'accueil.
pub const FORME: f32 = 16. / 9.;
/// Aucune n'est montrée plus large.
const LARGEUR: u32 = 1280;
/// Une page s'illustre avec une image couchée, assez grande : ni une icône, ni un portrait, ni un bandeau.
const COUCHEE: std::ops::RangeInclusive<f32> = 1.2..=2.6;
const ASSEZ_LARGE: u32 = 640;
/// Au-delà, une page n'est pas lue en entier : son image d'ouverture est au début.
const DEBUT_D_UNE_PAGE: usize = 4 << 20;
/// Les fichiers regardés dans un dossier, au plus.
const FICHIERS: usize = 4000;
const FORMATS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];

/// Ce qu'on sait de l'image d'un dépôt.
#[derive(Clone)]
pub enum Vignette {
    EnCours,
    Prete(Arc<Tailles>),
    Aucune,
}

/// Les images trouvées, par dossier de dépôt.
#[derive(Default)]
pub struct Vignettes {
    connues: HashMap<PathBuf, Vignette>,
}

impl Vignettes {
    /// Ce qu'on sait. `None` : il faut la chercher, et elle est notée comme en cours.
    pub fn demander(&mut self, dossier: &Path) -> Option<Vignette> {
        if let Some(connue) = self.connues.get(dossier) {
            return Some(connue.clone());
        }
        (self.connues).insert(dossier.to_path_buf(), Vignette::EnCours);
        None
    }

    pub fn ranger(&mut self, dossier: &Path, trouvee: Option<Tailles>) {
        let vignette = match trouvee {
            Some(tailles) => Vignette::Prete(Arc::new(tailles)),
            None => Vignette::Aucune,
        };
        self.connues.insert(dossier.to_path_buf(), vignette);
    }

    /// La bibliothèque a changé : les dépôts remplacés rendent leur mémoire, et ceux qui n'avaient pas
    /// d'image sont regardés de nouveau, au cas où le leur arrive.
    pub fn trier(&mut self, sujets: &[Sujet], cx: &mut App) {
        self.connues.retain(|dossier, vignette| {
            let montre = (sujets.iter())
                .filter_map(|sujet| sujet.depots.first())
                .any(|depot| depot.dossier == *dossier);
            match vignette {
                Vignette::EnCours => true,
                Vignette::Aucune => false,
                Vignette::Prete(_) if montre => true,
                Vignette::Prete(tailles) => {
                    tailles.rendre(cx);
                    false
                }
            }
        });
    }
}

/// Où chercher l'image d'un sujet : son dernier dépôt, puis ceux dont il montre encore une vue.
pub fn ou_chercher(sujet: &Sujet) -> Vec<DepotLu> {
    let mut depots: Vec<&DepotLu> = sujet.depots.first().into_iter().collect();
    for vue in sujet.vues(None) {
        if !depots.iter().any(|depot| depot.cle == vue.depot.cle) {
            depots.push(vue.depot);
        }
    }
    depots.into_iter().cloned().collect()
}

/// Trouve l'image et la prépare. Prend du temps : à faire hors du fil de l'interface.
pub fn preparer(depots: &[DepotLu]) -> Option<Tailles> {
    (depots.iter())
        .find_map(|depot| candidates(&depot.dossier, &depot.depot).find_map(|chemin| lire(&chemin)))
}

/// Ce dépôt a-t-il une image à montrer sur l'accueil ?
pub fn en_a_une(dossier: &Path, depot: &Depot) -> bool {
    candidates(dossier, depot).any(|chemin| image::image_dimensions(chemin).is_ok())
}

/// Les images possibles d'un dépôt, de la plus parlante à la moins parlante. La recherche dans le dossier
/// ne se fait que si on en arrive là.
fn candidates<'a>(dossier: &'a Path, depot: &'a Depot) -> impl Iterator<Item = PathBuf> + 'a {
    let choisie = (depot.image.iter())
        .filter(|image| reste_dans_le_depot(image))
        .map(|image| dossier.join(image));
    let premiere = depot.premiere;
    let mut vues: Vec<_> = depot.vues.iter().collect();
    vues.sort_by_key(|vue| Some(vue.genre) != premiere);
    let des_vues = vues.into_iter().flat_map(move |vue| {
        let mut elements: Vec<&Element> = vue.elements.iter().collect();
        elements.sort_by_key(|element| !element.en_premier);
        (elements.into_iter()).flat_map(move |element| d_un_element(dossier, vue.genre, element))
    });
    choisie
        .chain(des_vues)
        .chain(std::iter::once_with(move || la_plus_riche(dossier)).flatten())
}

fn d_un_element(dossier: &Path, genre: Genre, element: &Element) -> Vec<PathBuf> {
    let mut images = Vec::new();
    images.extend((element.affiche.iter()).filter(|image| reste_dans_le_depot(image)));
    let fichier = (element.fichier.as_ref()).filter(|fichier| reste_dans_le_depot(fichier));
    if genre.est_une_image() {
        images.extend(fichier);
    }
    let mut chemins: Vec<PathBuf> = images.iter().map(|image| dossier.join(image)).collect();
    if genre == Genre::Page
        && let Some(page) = fichier
        && let Some(image) = d_une_page(dossier, page)
    {
        chemins.push(image);
    }
    chemins
}

/// La première image couchée que cite une page : c'est d'ordinaire son ouverture.
fn d_une_page(depot: &Path, page: &str) -> Option<PathBuf> {
    let octets = std::fs::read(depot.join(page)).ok()?;
    let debut = String::from_utf8_lossy(&octets[..octets.len().min(DEBUT_D_UNE_PAGE)]);
    let dossier = Path::new(page).parent().unwrap_or(Path::new(""));
    images_citees(&debut)
        .filter(|citee| reste_dans_le_depot(citee))
        .map(|citee| depot.join(dossier).join(citee))
        .find(|chemin| est_couchee(chemin))
}

/// Les chemins d'images écrits dans une page, dans l'ordre. Un chemin s'arrête à ce qui l'entoure : un
/// guillemet, une parenthèse, un blanc.
fn images_citees(page: &str) -> impl Iterator<Item = &str> {
    page.split(|c: char| c.is_whitespace() || "\"'`()<>,;=".contains(c))
        // Une image écrite dans la page elle-même n'a pas de chemin.
        .filter(|mot| mot.len() < 300 && !mot.starts_with("data:"))
        .filter(|mot| est_une_image(Path::new(mot)))
}

fn est_une_image(chemin: &Path) -> bool {
    (chemin.extension())
        .map(|format| format.to_string_lossy().to_lowercase())
        .is_some_and(|format| FORMATS.contains(&format.as_str()))
}

/// Elle peut illustrer un livrable. Ne lit que le début du fichier.
fn est_couchee(chemin: &Path) -> bool {
    image::image_dimensions(chemin).is_ok_and(|(large, haut)| {
        large >= ASSEZ_LARGE && COUCHEE.contains(&(large as f32 / haut.max(1) as f32))
    })
}

/// L'image couchée la plus lourde du dossier : la plus riche. Un fond uni ou un motif répété est grand, mais
/// ne pèse rien.
fn la_plus_riche(dossier: &Path) -> Option<PathBuf> {
    let mut images: Vec<(u64, PathBuf)> = Vec::new();
    let (mut a_lire, mut vus) = (vec![dossier.to_path_buf()], 0);
    while let Some(dossier) = a_lire.pop() {
        for entree in std::fs::read_dir(dossier).ok()?.flatten() {
            vus += 1;
            let (chemin, Ok(sorte)) = (entree.path(), entree.file_type()) else {
                continue;
            };
            if sorte.is_dir() {
                a_lire.push(chemin);
            } else if est_une_image(&chemin) {
                images.push((entree.metadata().map_or(0, |infos| infos.len()), chemin));
            }
        }
        if vus > FICHIERS {
            break;
        }
    }
    images.sort_by(|a, b| b.cmp(a));
    (images.into_iter().take(24))
        .map(|(_, chemin)| chemin)
        .find(|chemin| est_couchee(chemin))
}

/// Lit une image, la coupe à la forme de l'accueil et la réduit. Une image haute perd surtout son bas : ce
/// qu'elle montre est rarement tout en dessous.
fn lire(chemin: &Path) -> Option<Tailles> {
    let image = image::ImageReader::open(chemin)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .inspect_err(|erreur| log::warn!("unreadable image, {}: {erreur}", chemin.display()))
        .ok()?;
    let (large, haut) = (image.width(), image.height());
    let (l, h) = (large as f32, haut as f32);
    let (coupe_l, coupe_h) = if l / h > FORME {
        ((h * FORME) as u32, haut)
    } else {
        (large, (l / FORME) as u32)
    };
    let (coupe_l, coupe_h) = (coupe_l.max(1), coupe_h.max(1));
    let image = image.crop_imm(
        (large - coupe_l) / 2,
        (haut - coupe_h) / 3,
        coupe_l,
        coupe_h,
    );
    let image = if coupe_l > LARGEUR {
        image.resize_exact(
            LARGEUR,
            (LARGEUR as f32 / FORME) as u32,
            image::imageops::FilterType::Triangle,
        )
    } else {
        image
    };
    images::preparer(image.into_rgba8()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bibliotheque;
    use std::fs;

    fn image(dossier: &Path, nom: &str, large: u32, haut: u32) {
        let chemin = dossier.join(nom);
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        image::RgbaImage::from_pixel(large, haut, image::Rgba([9, 9, 9, 255]))
            .save(chemin)
            .unwrap();
    }

    /// Un dépôt avec ces vues, dans une bibliothèque à lui.
    fn depot(racine: &Path, suite: &str) -> (PathBuf, DepotLu) {
        let dossier = racine.join("port/2026-12-24-1000-lieux");
        fs::create_dir_all(&dossier).unwrap();
        let json = format!(r#"{{"sujet": "Le port", "fil": "Lieux", {suite}}}"#);
        fs::write(dossier.join("depot.json"), json).unwrap();
        let biblio = bibliotheque::lire(racine);
        assert_eq!(biblio.problemes, Vec::<String>::new());
        (dossier, biblio.sujets[0].depots[0].clone())
    }

    fn premiere(depot: &DepotLu) -> Option<String> {
        let chemin = candidates(&depot.dossier, &depot.depot).find(|chemin| chemin.is_file())?;
        let nom = chemin.strip_prefix(&depot.dossier).unwrap();
        Some(nom.to_string_lossy().replace('\\', "/"))
    }

    #[test]
    fn l_image_nommee_passe_avant_les_autres() {
        let racine = tempfile::tempdir().unwrap();
        let (dossier, depot) = depot(
            racine.path(),
            r#""image": "vue/port.png", "vues": [{"vue": "jouer", "programme": "jeu.exe", "affiche": "affiche.png"}]"#,
        );
        assert_eq!(premiere(&depot), None);
        assert!(!en_a_une(&dossier, &depot.depot));
        image(&dossier, "affiche.png", 40, 30);
        assert_eq!(premiere(&depot).as_deref(), Some("affiche.png"));
        image(&dossier, "vue/port.png", 40, 30);
        assert_eq!(premiere(&depot).as_deref(), Some("vue/port.png"));
        assert!(en_a_une(&dossier, &depot.depot));
    }

    #[test]
    fn une_page_donne_sa_premiere_image_couchee() {
        let racine = tempfile::tempdir().unwrap();
        let (dossier, depot) = depot(
            racine.path(),
            r#""vues": [{"vue": "page", "fichier": "page/index.html"}]"#,
        );
        fs::create_dir_all(dossier.join("page")).unwrap();
        fs::write(
            dossier.join("page/index.html"),
            r#"<img src="data:image/png;base64,AAAA.png"><img src="../../dehors.png">
               <img src="images/icone.png"><img src='images/portrait.png'>
               <style>body{background:url(images/ouverture.png)}</style><img src="images/autre.png">"#,
        )
        .unwrap();
        // Rien de ce que la page cite n'est là : la plus grande du dossier fait l'affaire.
        image(&dossier, "ailleurs/plan.png", 700, 400);
        assert_eq!(premiere(&depot).as_deref(), Some("ailleurs/plan.png"));
        image(&dossier, "page/images/icone.png", 64, 64);
        image(&dossier, "page/images/portrait.png", 700, 1200);
        image(&dossier, "page/images/ouverture.png", 1400, 600);
        image(&dossier, "page/images/autre.png", 1600, 900);
        assert_eq!(
            premiere(&depot).as_deref(),
            Some("page/images/ouverture.png")
        );
    }

    #[test]
    fn une_image_prend_la_forme_de_l_accueil() {
        let racine = tempfile::tempdir().unwrap();
        for (large, haut, attendu) in [(3200, 1000, (1280, 720)), (300, 900, (300, 168))] {
            image(racine.path(), "a.png", large, haut);
            let tailles = lire(&racine.path().join("a.png")).unwrap();
            assert_eq!((tailles.largeur, tailles.hauteur), attendu);
        }
        fs::write(racine.path().join("b.png"), "rien").unwrap();
        assert!(lire(&racine.path().join("b.png")).is_none());
    }
}
