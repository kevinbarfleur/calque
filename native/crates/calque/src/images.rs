//! Les images : lues et réduites hors du fil de l'interface, puis gardées le temps qu'on les regarde.
//!
//! La carte graphique ne sait pas bien réduire une grande image : un plan de 3000 pixels montré sur
//! 600 scintille et perd ses traits fins. Chaque image est donc préparée en plusieurs tailles, chacune
//! moitié de la précédente, et l'écran reçoit la plus petite qui suffit.

use gpui_kit::{App, RenderImage, SharedString, Window};
use smallvec::smallvec;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// La plus petite taille préparée.
const PLUS_PETIT_COTE: u32 = 200;
/// Au-delà, une image est réduite dès la lecture : aucun écran ne la montrerait entière.
const PLUS_GRAND_COTE: u32 = 16_384;
/// La mémoire que peuvent garder les images qu'on ne regarde plus.
const RESERVE: usize = 600 << 20;

/// Une image et ses versions réduites, de la plus grande à la plus petite.
pub struct Tailles {
    pub largeur: u32,
    pub hauteur: u32,
    niveaux: Vec<Arc<RenderImage>>,
    /// Ce qu'elle occupe en mémoire, en octets.
    poids: usize,
}

impl Tailles {
    /// La version à montrer quand un pixel de l'image couvre `echelle` pixels de l'écran.
    pub fn pour(&self, echelle: f32) -> &Arc<RenderImage> {
        &self.niveaux[niveau(echelle, self.niveaux.len())]
    }

    /// Une version d'au moins `largeur` pixels de large, pour une vignette.
    pub fn vignette(&self, largeur: f32) -> &Arc<RenderImage> {
        self.pour(largeur / self.largeur.max(1) as f32)
    }

    /// Rend la place qu'elle prend dans la carte graphique : plus personne ne la montre.
    pub fn rendre(&self, cx: &mut App) {
        for niveau in &self.niveaux {
            cx.drop_image(niveau.clone(), None);
        }
    }
}

/// Le rang de la plus petite version encore assez grande.
fn niveau(echelle: f32, combien: usize) -> usize {
    if echelle >= 1. || !echelle.is_finite() || echelle <= 0. {
        return 0;
    }
    ((1. / echelle).log2().floor() as usize).min(combien.saturating_sub(1))
}

/// Où en est la lecture d'une image.
#[derive(Clone)]
pub enum Lecture {
    EnCours,
    Prete(Arc<Tailles>),
    Ratee(SharedString),
}

/// Les images lues, par chemin.
#[derive(Default)]
pub struct Images {
    lues: HashMap<PathBuf, Lecture>,
    /// De la moins récemment demandée à la plus récente, avec le dessin de la fenêtre qui l'a
    /// demandée.
    ordre: Vec<(PathBuf, u64)>,
    dessin: u64,
}

impl Images {
    /// La fenêtre se redessine : ce qu'elle demande à partir de maintenant est ce qu'on regarde.
    pub fn nouveau_dessin(&mut self) {
        self.dessin += 1;
    }

    /// Ce qu'on sait d'une image. `None` : il faut la lire, et elle est notée comme en cours.
    pub fn demander(&mut self, chemin: &Path) -> Option<Lecture> {
        if let Some(rang) = self.ordre.iter().position(|(autre, _)| autre == chemin) {
            let (chemin, _) = self.ordre.remove(rang);
            self.ordre.push((chemin, self.dessin));
        }
        if let Some(lecture) = self.lues.get(chemin) {
            return Some(lecture.clone());
        }
        self.lues.insert(chemin.to_path_buf(), Lecture::EnCours);
        self.ordre.push((chemin.to_path_buf(), self.dessin));
        None
    }

    /// Range une image lue, et rend la mémoire des plus anciennes. Jamais celle d'une image qu'on
    /// regarde : elle serait relue aussitôt, sans fin.
    pub fn ranger(&mut self, chemin: &Path, lecture: Lecture, cx: &mut App) {
        self.lues.insert(chemin.to_path_buf(), lecture);
        while self.poids() > RESERVE
            && self
                .ordre
                .first()
                .is_some_and(|(_, dessin)| *dessin < self.dessin)
        {
            let (ancienne, _) = self.ordre.remove(0);
            self.oublier(&ancienne, None, cx);
        }
    }

    fn poids(&self) -> usize {
        self.lues
            .values()
            .map(|lecture| match lecture {
                Lecture::Prete(tailles) => tailles.poids,
                _ => 0,
            })
            .sum()
    }

    /// Oublie tout : la bibliothèque a changé, un fichier de même nom a pu être remplacé.
    pub fn vider(&mut self, mut window: Option<&mut Window>, cx: &mut App) {
        for (chemin, _) in std::mem::take(&mut self.ordre) {
            self.oublier(&chemin, window.as_deref_mut(), cx);
        }
        self.lues.clear();
    }

    /// Oublie une image : son fichier n'est plus là, un autre peut prendre son nom.
    pub fn retirer(&mut self, chemin: &Path, cx: &mut App) {
        self.ordre.retain(|(autre, _)| autre != chemin);
        self.oublier(chemin, None, cx);
    }

    fn oublier(&mut self, chemin: &Path, mut window: Option<&mut Window>, cx: &mut App) {
        if let Some(Lecture::Prete(tailles)) = self.lues.remove(chemin) {
            for niveau in &tailles.niveaux {
                cx.drop_image(niveau.clone(), window.as_deref_mut());
            }
        }
    }
}

/// Lit une image et prépare ses tailles. Prend du temps : à faire hors du fil de l'interface.
pub fn lire(chemin: &Path) -> Lecture {
    match decoder(chemin) {
        Ok(tailles) => Lecture::Prete(Arc::new(tailles)),
        Err(erreur) => {
            log::warn!("image illisible, {} : {erreur}", chemin.display());
            Lecture::Ratee(erreur.into())
        }
    }
}

fn decoder(chemin: &Path) -> Result<Tailles, String> {
    let mut image = image::ImageReader::open(chemin)
        .map_err(|_| "le fichier n'est pas là".to_string())?
        .with_guessed_format()
        .map_err(|erreur| erreur.to_string())?
        .decode()
        .map_err(|erreur| format!("ce n'est pas une image lisible ({erreur})"))?;
    if image.width().max(image.height()) > PLUS_GRAND_COTE {
        image = image.thumbnail(PLUS_GRAND_COTE, PLUS_GRAND_COTE);
    }
    preparer(image.into_rgba8())
}

/// Prépare toutes les tailles d'une image déjà lue.
pub fn preparer(mut pixels: image::RgbaImage) -> Result<Tailles, String> {
    let (largeur, hauteur) = pixels.dimensions();
    if largeur == 0 || hauteur == 0 {
        return Err("l'image est vide".to_string());
    }
    // La carte graphique attend bleu, vert, rouge.
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let mut niveaux = Vec::new();
    let mut poids = 0;
    loop {
        poids += pixels.as_raw().len();
        let petite = pixels.width().max(pixels.height()) <= PLUS_PETIT_COTE
            || pixels.width() < 2
            || pixels.height() < 2;
        let suivante = (!petite).then(|| moitie(&pixels));
        niveaux.push(Arc::new(RenderImage::new(smallvec![image::Frame::new(
            pixels
        )])));
        match suivante {
            Some(suivante) => pixels = suivante,
            None => break,
        }
    }
    Ok(Tailles {
        largeur,
        hauteur,
        niveaux,
        poids,
    })
}

/// La même image deux fois plus petite : chaque pixel est la moyenne de quatre.
fn moitie(image: &image::RgbaImage) -> image::RgbaImage {
    let (largeur, hauteur) = (image.width() / 2, image.height() / 2);
    let ligne = image.width() as usize * 4;
    let source = image.as_raw();
    let mut sortie = Vec::with_capacity(largeur as usize * hauteur as usize * 4);
    for y in 0..hauteur as usize {
        let haut = &source[2 * y * ligne..][..ligne];
        let bas = &source[(2 * y + 1) * ligne..][..ligne];
        for (h, b) in haut
            .chunks_exact(8)
            .zip(bas.chunks_exact(8))
            .take(largeur as usize)
        {
            for canal in 0..4 {
                let somme = u16::from(h[canal])
                    + u16::from(h[canal + 4])
                    + u16::from(b[canal])
                    + u16::from(b[canal + 4]);
                sortie.push(((somme + 2) / 4) as u8);
            }
        }
    }
    image::RgbaImage::from_raw(largeur, hauteur, sortie).expect("quatre octets par pixel")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_version_montree_est_la_plus_petite_qui_suffit() {
        assert_eq!(niveau(2., 4), 0);
        assert_eq!(niveau(1., 4), 0);
        assert_eq!(niveau(0.6, 4), 0);
        assert_eq!(niveau(0.5, 4), 1);
        assert_eq!(niveau(0.3, 4), 1);
        assert_eq!(niveau(0.1, 4), 3);
        assert_eq!(niveau(0.001, 4), 3, "jamais plus petite que la dernière");
        assert_eq!(niveau(f32::NAN, 4), 0);
    }

    #[test]
    fn une_moitie_garde_la_moyenne() {
        let image = image::RgbaImage::from_fn(5, 4, |x, _| {
            image::Rgba(if x % 2 == 0 {
                [0, 0, 0, 255]
            } else {
                [200, 100, 50, 255]
            })
        });
        let petite = moitie(&image);
        assert_eq!(petite.dimensions(), (2, 2));
        assert!(petite.pixels().all(|pixel| pixel.0 == [100, 50, 25, 255]));
    }

    #[test]
    fn une_image_lue_a_toutes_ses_tailles() {
        let dossier = tempfile::tempdir().unwrap();
        let chemin = dossier.path().join("plan.png");
        image::RgbaImage::from_pixel(900, 300, image::Rgba([10, 20, 30, 255]))
            .save(&chemin)
            .unwrap();
        let Lecture::Prete(tailles) = lire(&chemin) else {
            panic!("l'image se lit");
        };
        assert_eq!((tailles.largeur, tailles.hauteur), (900, 300));
        // 900, 450, 225, 112.
        assert_eq!(tailles.niveaux.len(), 4);
        let pixels = 900 * 300 + 450 * 150 + 225 * 75 + 112 * 37;
        assert_eq!(tailles.poids, 4 * pixels);
        std::fs::write(&chemin, "pas une image").unwrap();
        assert!(matches!(lire(&chemin), Lecture::Ratee(_)));
        assert!(matches!(
            lire(&dossier.path().join("absente.png")),
            Lecture::Ratee(_)
        ));
    }
}
