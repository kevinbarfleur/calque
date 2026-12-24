//! Donne au programme ses icônes et son nom.
//!
//! `branding/icon.svg` (thème clair) et `branding/icon-dark-theme.svg` (thème sombre) sont dessinées
//! ici à toutes les tailles que Windows demande, puis rangées dans les ressources du programme.
//! L'icône claire porte le numéro 1 : c'est celle que l'Explorateur montre. La sombre porte le
//! numéro 2 ; `systeme.rs` la donne à la fenêtre quand la barre des tâches est sombre.

use std::path::{Path, PathBuf};

/// Les tailles auxquelles Windows montre l'icône d'un programme.
const TAILLES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ici = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("donné par cargo"));
    let sortie = PathBuf::from(std::env::var("OUT_DIR").expect("donné par cargo"));
    let mut ressources = winresource::WindowsResource::new();
    for (source, numero) in [("icon.svg", "1"), ("icon-dark-theme.svg", "2")] {
        let svg = ici.join("../../../branding").join(source);
        println!("cargo:rerun-if-changed={}", svg.display());
        let ico = sortie.join(source).with_extension("ico");
        std::fs::write(&ico, ranger(&dessiner(&svg))).expect("l'icône s'écrit");
        ressources.set_icon_with_id(ico.to_str().expect("un chemin lisible"), numero);
    }
    ressources
        .set("FileDescription", "Calque")
        .set("ProductName", "Calque")
        .set("InternalName", "calque")
        .set("OriginalFilename", "Calque.exe");
    ressources.compile().expect("les ressources se compilent");
}

/// L'icône à chaque taille, en PNG.
fn dessiner(svg: &Path) -> Vec<(u32, Vec<u8>)> {
    let texte = std::fs::read(svg)
        .unwrap_or_else(|erreur| panic!("{} ne se lit pas : {erreur}", svg.display()));
    let dessin = resvg::usvg::Tree::from_data(&texte, &resvg::usvg::Options::default())
        .unwrap_or_else(|erreur| panic!("{} n'est pas un SVG : {erreur}", svg.display()));
    TAILLES
        .iter()
        .map(|&taille| {
            let mut image = resvg::tiny_skia::Pixmap::new(taille, taille).expect("une taille");
            let echelle = taille as f32 / dessin.size().width().max(dessin.size().height());
            let echelle = resvg::tiny_skia::Transform::from_scale(echelle, echelle);
            resvg::render(&dessin, echelle, &mut image.as_mut());
            (taille, image.encode_png().expect("l'image s'écrit en PNG"))
        })
        .collect()
}

/// Un fichier `.ico` qui garde chaque PNG tel quel : Windows sait les lire ainsi.
fn ranger(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut fichier = Vec::new();
    // Réservé, puis 1 pour une icône, puis le nombre d'images.
    for nombre in [0, 1, images.len() as u16] {
        fichier.extend_from_slice(&nombre.to_le_bytes());
    }
    let mut place = 6 + 16 * images.len() as u32;
    for (taille, png) in images {
        // Une taille de 256 s'écrit 0.
        let cote = u8::try_from(*taille).unwrap_or(0);
        fichier.extend_from_slice(&[cote, cote, 0, 0]);
        // Un plan, 32 bits par pixel.
        fichier.extend_from_slice(&1u16.to_le_bytes());
        fichier.extend_from_slice(&32u16.to_le_bytes());
        fichier.extend_from_slice(&(png.len() as u32).to_le_bytes());
        fichier.extend_from_slice(&place.to_le_bytes());
        place += png.len() as u32;
    }
    for (_, png) in images {
        fichier.extend_from_slice(png);
    }
    fichier
}
