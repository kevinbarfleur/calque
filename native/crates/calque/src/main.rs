//! Calque : un seul endroit pour essayer ce que les fils livrent, et leur répondre.
//!
//! Les fils déposent leur travail dans un dossier (`bibliotheque`, `depot`). Calque le montre : la
//! liste des sujets à gauche, le sujet ouvert au centre, avec un bouton pour passer du niveau jouable
//! à sa carte, ses dessins et sa fiche, et l'avis de Kévin à droite (`fenetre`).

// Une application à fenêtre : sans cette ligne, Windows ouvrirait aussi une console.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod apparence;
mod bibliotheque;
mod brouillons;
mod depot;
mod fenetre;
mod images;
mod jeu;
mod journal;
mod lien;
mod paquet;
mod programme;
mod raccourcis;
mod reglages;
mod retours;
mod systeme;
mod temps;
mod web;

use depot::Genre;
use std::path::PathBuf;

/// Ce qu'on peut demander au lancement. Sert surtout aux essais.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Demandes {
    /// `--livrables <dossier>` : le dossier à ouvrir.
    pub livrables: Option<PathBuf>,
    /// `--sujet <nom du dossier>` : le sujet à ouvrir.
    pub sujet: Option<String>,
    /// `--vue <genre>` : la vue à montrer.
    pub vue: Option<Genre>,
    /// `--jouer` : lancer le niveau tout de suite.
    pub jouer: bool,
    /// `--muet` : les niveaux lancés ne s'entendent pas.
    pub muet: bool,
    /// `--releve` : une ancienne version se ferme, et celle-ci prend sa place.
    pub releve: bool,
}

impl Demandes {
    fn lire(arguments: impl IntoIterator<Item = String>) -> Self {
        let mut demandes = Self::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--livrables" => demandes.livrables = arguments.next().map(PathBuf::from),
                "--sujet" => demandes.sujet = arguments.next(),
                "--vue" => demandes.vue = arguments.next().and_then(|vue| Genre::depuis(&vue)),
                "--jouer" => demandes.jouer = true,
                "--muet" => demandes.muet = true,
                programme::RELEVE => demandes.releve = true,
                _ => {}
            }
        }
        demandes
    }
}

fn main() {
    let demandes = Demandes::lire(std::env::args().skip(1));
    let dossier = reglages::dossier();
    // Gardé jusqu'à la fin : c'est lui qui dit qu'un Calque est ouvert.
    let programme::Place::Libre(_verrou) = programme::prendre_la_place(&dossier, demandes.releve)
    else {
        if let Some(fenetre) = programme::fenetre_ouverte(&dossier) {
            systeme::ramener_devant(fenetre);
        }
        return;
    };
    journal::commencer(&dossier);
    log::info!("Calque {}", env!("CARGO_PKG_VERSION"));
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            // Lus avant la première image : la fenêtre s'ouvre où elle était, dans ses couleurs.
            reglages::installer(cx);
            ui::fonts::load(cx);
            apparence::installer(cx);
            fenetre::ouvrir(demandes, cx);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_demandes_se_lisent_dans_n_importe_quel_ordre() {
        let lire = |ligne: &str| Demandes::lire(ligne.split(' ').map(String::from));
        let demandes = lire("--vue carte --sujet aubepine --livrables /tmp/l --muet");
        assert_eq!(demandes.vue, Some(Genre::Carte));
        assert_eq!(demandes.sujet.as_deref(), Some("aubepine"));
        assert_eq!(demandes.livrables, Some(PathBuf::from("/tmp/l")));
        assert!(demandes.muet && !demandes.jouer);
        assert_eq!(lire("--vue plan --inconnu"), Demandes::default());
    }
}
