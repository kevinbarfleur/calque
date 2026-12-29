//! Calque : un seul endroit pour essayer ce que les agents livrent, et y laisser ses notes.
//!
//! Les agents déposent leur travail dans un dossier (`bibliotheque`, `depot`). Calque le montre : la
//! liste des sujets à gauche, le sujet ouvert au centre, avec un bouton pour passer du jeu à sa carte,
//! ses dessins et sa fiche, et la note de cette vue à droite (`fenetre`, `retours`). Un agent qui
//! travaille sur le même ordinateur demande le reste au programme, sans fenêtre (`commandes`).

// Une application à fenêtre : sans cette ligne, Windows ouvrirait aussi une console.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod apparence;
mod bibliotheque;
mod brouillons;
mod commandes;
mod depot;
mod document;
mod fenetre;
mod images;
mod jeu;
mod journal;
mod lien;
mod paquet;
mod programme;
mod raccourcis;
mod rayons;
mod reglages;
mod retours;
mod signes;
mod sortes;
mod systeme;
mod temps;
mod vignette;
mod web;

use commandes::{AMontrer, ARanger, Commande};
use depot::Genre;
use std::io::Write as _;
use std::path::PathBuf;
use std::time::Duration;

/// Ce qu'on peut demander au lancement.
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
    /// `--reduit` : s'ouvrir dans la barre des tâches, sans prendre la main.
    pub reduit: bool,
    /// `--ouvrir calque://<sujet>/<vue>/<numéro>` : le lien que la personne vient de suivre.
    pub ouvrir: Option<String>,
    /// Ce qui se fait sans ouvrir de fenêtre.
    pub commande: Option<Commande>,
}

impl Demandes {
    fn lire(arguments: impl IntoIterator<Item = String>) -> Self {
        let mut demandes = Self::default();
        let arguments: Vec<String> = arguments.into_iter().collect();
        // Un lien vient de n'importe où sur le web. Ce qu'il traînerait avec lui n'est pas lu.
        if arguments
            .first()
            .is_some_and(|mot| mot == programme::OUVRIR)
        {
            demandes.ouvrir = Some(arguments.into_iter().nth(1).unwrap_or_default());
            return demandes;
        }
        let (mut vue, mut element, mut dossier) = (None, None, None);
        let mut arguments = arguments.into_iter().peekable();
        while let Some(argument) = arguments.next() {
            match argument.as_str() {
                "--livrables" => demandes.livrables = arguments.next().map(PathBuf::from),
                "--sujet" => demandes.sujet = arguments.next(),
                "--vue" => vue = arguments.next(),
                "--element" => element = arguments.next(),
                "--dossier" => dossier = arguments.next(),
                "--montrer" => {
                    let sujet = arguments.next_if(|suivant| !suivant.starts_with('-'));
                    demandes.commande = Some(Commande::Montrer(AMontrer {
                        sujet,
                        ..AMontrer::default()
                    }));
                }
                "--lien" => {
                    let sujet = arguments.next_if(|suivant| !suivant.starts_with('-'));
                    demandes.commande = Some(Commande::Lien(AMontrer {
                        sujet,
                        ..AMontrer::default()
                    }));
                }
                "--rangement" => demandes.commande = Some(Commande::Rangement),
                "--revue" => demandes.commande = Some(Commande::Revue),
                "--ranger" => {
                    let mut quoi = Vec::new();
                    while let Some(nom) = arguments.next_if(|suivant| !suivant.starts_with('-')) {
                        quoi.push(nom);
                    }
                    demandes.commande = Some(Commande::Ranger(ARanger {
                        quoi,
                        dossier: None,
                    }));
                }
                "--jouer" => demandes.jouer = true,
                "--muet" => demandes.muet = true,
                programme::RELEVE => demandes.releve = true,
                programme::REDUIT => demandes.reduit = true,
                "--accueil" => demandes.commande = Some(Commande::Accueil),
                "--verifier" => {
                    demandes.commande = Some(avec(&mut arguments, Commande::Verifier));
                }
                "--deposer" => {
                    demandes.commande = Some(avec(&mut arguments, Commande::Deposer));
                }
                "--skill" => demandes.commande = Some(avec(&mut arguments, Commande::Skill)),
                // Avant la version 1.0, les notes étaient des avis.
                "--notes" | "--avis" => {
                    let quoi = arguments.next_if(|suivant| !suivant.starts_with('-'));
                    demandes.commande = Some(Commande::Notes(quoi));
                }
                // Un agent qui se trompe lit l'aide : la fenêtre de quelqu'un ne s'ouvre pas pour ça.
                inconnu if inconnu.starts_with('-') || inconnu == "/?" => {
                    demandes.commande = Some(Commande::Aide);
                }
                _ => {}
            }
        }
        match &mut demandes.commande {
            Some(Commande::Montrer(voulu) | Commande::Lien(voulu)) => {
                (voulu.vue, voulu.element) = (vue, element)
            }
            Some(Commande::Ranger(voulu)) => voulu.dossier = dossier,
            _ => demandes.vue = vue.and_then(|vue| Genre::depuis(&vue)),
        }
        demandes
    }
}

/// Une commande et son dossier. Sans dossier, l'aide.
fn avec(
    arguments: &mut impl Iterator<Item = String>,
    commande: impl FnOnce(PathBuf) -> Commande,
) -> Commande {
    arguments
        .next()
        .map_or(Commande::Aide, |dossier| commande(dossier.into()))
}

fn main() {
    let demandes = Demandes::lire(std::env::args().skip(1));
    if let Some(commande) = &demandes.commande {
        systeme::rejoindre_le_terminal();
        programme::se_faire_trouver(&reglages::dossier());
        let fait = commandes::faire(commande, &reglages::livrables(demandes.livrables.clone()));
        let (Ok(dit) | Err(dit)) = &fait;
        let _ = writeln!(std::io::stdout(), "{dit}");
        // Un autre dossier de livrables n'est pas celui que la personne regarde.
        if fait.is_ok() && commande.reveille() && demandes.livrables.is_none() {
            let _ = match programme::reveiller(&reglages::dossier()) {
                Ok(false) => Ok(()),
                Ok(true) => writeln!(
                    std::io::stdout(),
                    "Calque was closed: it is opening, minimised in the taskbar."
                ),
                Err(erreur) => writeln!(
                    std::io::stdout(),
                    "Calque is closed, and could not open: {erreur}"
                ),
            };
        }
        std::process::exit(i32::from(fait.is_err()));
    }
    let dossier = reglages::dossier();
    // Un lien sans sujet ouvre Calque où il est.
    if let Some(lien) = (demandes.ouvrir.as_deref()).and_then(programme::Lien::lire) {
        // Le Calque ouvert, ou celui qui s'ouvre juste après, prend la demande.
        let demande = programme::Demande::Lien(lien);
        let _ = programme::demander(&dossier, &demande, Duration::ZERO);
    }
    // Gardé jusqu'à la fin : c'est lui qui dit qu'un Calque est ouvert.
    let programme::Place::Libre(_verrou) = programme::prendre_la_place(&dossier, demandes.releve)
    else {
        if let Some(fenetre) = programme::fenetre_ouverte(&dossier) {
            systeme::ramener_devant(fenetre);
        }
        return;
    };
    journal::commencer(&dossier);
    programme::dire_ou_il_est(&dossier);
    // Un Calque d'essai, avec son propre profil, ne prend pas les liens de la personne.
    if !reglages::profil_a_part()
        && let Err(erreur) = systeme::recevoir_les_liens(programme::PROTOCOLE, programme::OUVRIR)
    {
        log::warn!("links to Calque will not open it: {erreur}");
    }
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
        assert_eq!(lire("--vue plan fichier.txt"), Demandes::default());
    }

    #[test]
    fn une_commande_se_lit_avec_son_dossier() {
        let lire = |ligne: &str| {
            let demandes = Demandes::lire(ligne.split(' ').map(String::from));
            (demandes.commande, demandes.livrables)
        };
        assert_eq!(
            lire("--livrables /tmp/l --deposer combats"),
            (
                Some(Commande::Deposer("combats".into())),
                Some("/tmp/l".into())
            )
        );
        assert_eq!(lire("--rangement").0, Some(Commande::Rangement));
        assert_eq!(lire("--revue").0, Some(Commande::Revue));
        assert_eq!(lire("--accueil").0, Some(Commande::Accueil));
        assert_eq!(lire("--reduit").0, None);
        let ranger = |quoi: &[&str], dossier: Option<&str>| {
            Some(Commande::Ranger(ARanger {
                quoi: quoi.iter().map(|nom| nom.to_string()).collect(),
                dossier: dossier.map(String::from),
            }))
        };
        assert_eq!(
            lire("--ranger plage port --dossier Lieux --livrables /tmp/l"),
            (
                ranger(&["plage", "port"], Some("Lieux")),
                Some("/tmp/l".into())
            )
        );
        assert_eq!(
            lire("--dossier Lieux --ranger plage").0,
            ranger(&["plage"], Some("Lieux"))
        );
        assert_eq!(lire("--ranger plage").0, ranger(&["plage"], None));
        assert_eq!(lire("--avis").0, Some(Commande::Notes(None)));
        assert_eq!(
            lire("--notes combats").0,
            Some(Commande::Notes(Some("combats".into())))
        );
        assert_eq!(
            lire("--notes --livrables /tmp/l"),
            (Some(Commande::Notes(None)), Some("/tmp/l".into()))
        );
        let voulu = |sujet: Option<&str>, vue: Option<&str>, element: Option<&str>| {
            let [sujet, vue, element] = [sujet, vue, element].map(|mot| mot.map(String::from));
            Some(Commande::Montrer(AMontrer {
                sujet,
                vue,
                element,
            }))
        };
        assert_eq!(lire("--montrer").0, voulu(None, None, None));
        assert_eq!(
            lire("--vue carte --montrer combats --element 2").0,
            voulu(Some("combats"), Some("carte"), Some("2"))
        );
        for aide in ["--deposer", "--help", "-h", "/?", "--inconnu"] {
            assert_eq!(lire(aide).0, Some(Commande::Aide), "{aide}");
        }
        assert_eq!(lire("--releve").0, None);
        assert_eq!(
            lire("--lien combats --vue page").0,
            Some(Commande::Lien(AMontrer {
                sujet: Some("combats".into()),
                vue: Some("page".into()),
                element: None,
            }))
        );
    }

    #[test]
    fn un_lien_ne_fait_rien_d_autre_que_s_ouvrir() {
        let lire = |mots: &[&str]| Demandes::lire(mots.iter().map(|mot| mot.to_string()));
        let suivi = lire(&[
            "--ouvrir",
            "calque://combats",
            "--jouer",
            "--livrables",
            "x",
        ]);
        assert_eq!(
            suivi,
            Demandes {
                ouvrir: Some("calque://combats".into()),
                ..Demandes::default()
            }
        );
        assert_eq!(lire(&["--ouvrir"]).ouvrir, Some(String::new()));
    }
}
