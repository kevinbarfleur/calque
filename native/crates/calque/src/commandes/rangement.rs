//! Les commandes de la liste de gauche : `--rangement` dit comment elle est rangée, `--ranger` la range.

use super::enumerer;
use crate::bibliotheque::{self, Bibliotheque, Etat, Sujet, cle};
use crate::rayons::{Rayons, cle_du_rayon, nom_valable};
use crate::temps;
use jiff::Timestamp;
use std::path::Path;

/// Ce qu'on écrit à la place d'un nom pour sortir un sujet de son dossier.
const AUCUN: &str = "aucun";

/// Ce qu'il faut ranger, dans les mots de l'agent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ARanger {
    /// Des sujets, ou des dossiers entiers.
    pub quoi: Vec<String>,
    pub dossier: Option<String>,
}

/// La liste telle que la personne la voit.
pub(super) fn montrer(biblio: &Bibliotheque, maintenant: Timestamp) -> String {
    let ligne = |sujet: &Sujet| {
        let etat = match sujet.etat() {
            Etat::AVoir => "à voir",
            Etat::Note => "avec des notes",
            Etat::Bon => "c'est bon",
        };
        let quand = temps::long(sujet.date(), maintenant);
        format!("- {} ({etat} ; {quand})", sujet.nom)
    };
    let rayons = biblio.rayons();
    let libres: Vec<String> = biblio.sans_rayon().map(ligne).collect();
    let mut parts = vec![format!(
        "La liste de Calque : {}, {}.",
        combien(biblio.sujets.len(), "sujet"),
        combien(rayons.len(), "dossier")
    )];
    if !libres.is_empty() {
        parts.push(format!("Sans dossier\n{}", libres.join("\n")));
    }
    for rayon in &rayons {
        let sujets: Vec<String> = (rayon.sujets.iter()).map(|sujet| ligne(sujet)).collect();
        let sujets = if sujets.is_empty() {
            "(vide)".to_string()
        } else {
            sujets.join("\n")
        };
        parts.push(format!("« {} »\n{sujets}", rayon.nom));
    }
    if let Some(sujet) = biblio.sujets.first() {
        parts.push(format!(
            "Pour ranger : Calque.exe --ranger \"{}\" --dossier \"Nom du dossier\"",
            sujet.nom
        ));
    }
    parts.join("\n\n")
}

/// Range ce qui est nommé. Si un seul nom ne se trouve pas, rien ne bouge.
pub(super) fn ranger(livrables: &Path, voulu: &ARanger) -> Result<String, String> {
    let biblio = bibliotheque::lire(livrables);
    let rayons = biblio.rayons();
    let sujets = || enumerer(biblio.sujets.iter().map(|sujet| sujet.nom.as_str()));
    let dossiers = || enumerer(rayons.iter().map(|rayon| rayon.nom));
    let Some(dossier) = &voulu.dossier else {
        return Err(format!(
            "Il faut dire où : --dossier <nom>, après les sujets. Il y a déjà {}. « {AUCUN} » sort un \
             sujet de son dossier.",
            dossiers()
        ));
    };
    if voulu.quoi.is_empty() {
        return Err(format!(
            "Il faut dire quoi : --ranger <sujet> --dossier <nom>. Les sujets : {}.",
            sujets()
        ));
    }
    // Un dossier garde le nom qu'il a déjà.
    let nom = if cle(dossier) == AUCUN {
        String::new()
    } else {
        let nom = nom_valable(dossier)?;
        let deja = (rayons.iter()).find(|rayon| rayon.cle() == cle_du_rayon(&nom));
        deja.map_or(nom, |rayon| rayon.nom.to_string())
    };
    let mut seuls: Vec<String> = Vec::new();
    let mut entiers: Vec<(&str, Vec<String>)> = Vec::new();
    let mut dits: Vec<&str> = Vec::new();
    for quoi in &voulu.quoi {
        if let Some(sujet) = biblio.sujet(&cle(quoi)) {
            seuls.push(sujet.cle.clone());
            dits.push(&sujet.nom);
        } else if let Some(rayon) = (rayons.iter()).find(|rayon| rayon.cle() == cle_du_rayon(quoi))
        {
            let dedans = rayon.sujets.iter().map(|sujet| sujet.cle.clone());
            entiers.push((rayon.nom, dedans.collect()));
            dits.extend(rayon.sujets.iter().map(|sujet| sujet.nom.as_str()));
        } else {
            return Err(format!(
                "Rien n'a bougé : « {quoi} » n'est ni un sujet ni un dossier. Les sujets : {}. Les \
                 dossiers : {}.",
                sujets(),
                dossiers()
            ));
        }
    }
    Rayons::changer(livrables, |rayons| {
        for (ancien, dedans) in &entiers {
            if nom.is_empty() {
                rayons.enlever(ancien, dedans);
            } else {
                rayons.renommer(ancien, &nom, dedans);
            }
        }
        if !seuls.is_empty() {
            rayons.ranger(&seuls, &nom);
        }
    })
    .map_err(|erreur| format!("Rien n'a bougé : {erreur}"))?;
    let dits = enumerer(dits.into_iter());
    Ok(if nom.is_empty() {
        format!("Sans dossier : {dits}.")
    } else {
        format!("Dans le dossier « {nom} » : {dits}.")
    })
}

/// Où se pose un sujet dans la liste, une fois déposé.
pub(super) fn ou_est(biblio: &Bibliotheque, sujet: &str) -> String {
    let rayon = biblio.sujet(sujet).and_then(|sujet| biblio.rayon_de(sujet));
    match rayon {
        Some(nom) => format!(", dans le dossier « {nom} »"),
        None if biblio.rayons().is_empty() => String::new(),
        None => ", tout en haut, sans dossier".to_string(),
    }
}

fn combien(nombre: usize, quoi: &str) -> String {
    match nombre {
        0 => format!("aucun {quoi}"),
        1 => format!("1 {quoi}"),
        _ => format!("{nombre} {quoi}s"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn livrables(sujets: &[(&str, &str)]) -> tempfile::TempDir {
        let racine = tempfile::tempdir().unwrap();
        for (sujet, dossier) in sujets {
            let depot = racine.path().join(cle(sujet)).join("2026-12-24-2000-agent");
            std::fs::create_dir_all(&depot).unwrap();
            let json = serde_json::json!({
                "sujet": sujet, "fil": "Agent", "dossier": dossier,
                "vues": [{ "vue": "page", "adresse": "https://exemple.fr" }],
            });
            std::fs::write(depot.join("depot.json"), json.to_string()).unwrap();
        }
        racine
    }

    fn a_ranger(quoi: &[&str], dossier: &str) -> ARanger {
        ARanger {
            quoi: quoi.iter().map(|nom| nom.to_string()).collect(),
            dossier: (!dossier.is_empty()).then(|| dossier.to_string()),
        }
    }

    /// La liste, sans l'heure des livrables.
    fn liste(ici: &Path) -> String {
        montrer(&bibliotheque::lire(ici), Timestamp::now())
            .lines()
            .take_while(|ligne| !ligne.starts_with("Pour ranger"))
            .filter(|ligne| !ligne.is_empty())
            .map(|ligne| ligne.split(" ;").next().unwrap_or(ligne))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn un_agent_range_la_liste_et_la_relit() {
        let racine = livrables(&[
            ("La plage", ""),
            ("Le port", ""),
            ("Le crabe", "Monstres"),
            ("Un vieil essai", ""),
        ]);
        let ici = racine.path();
        let dit = ranger(ici, &a_ranger(&["la plage", "Le Port"], "Lieux"));
        assert_eq!(
            dit,
            Ok("Dans le dossier « Lieux » : « La plage » et « Le port ».".to_string())
        );
        // Un dossier entier change de nom, et un dossier garde le sien s'il est écrit autrement.
        ranger(ici, &a_ranger(&["monstre"], "Créatures")).unwrap();
        let dit = ranger(ici, &a_ranger(&["un-vieil-essai"], "archive"));
        assert_eq!(
            dit,
            Ok("Dans le dossier « Archives » : « Un vieil essai ».".to_string())
        );
        let dit = ranger(ici, &a_ranger(&["Le port"], "LIEU")).unwrap();
        assert!(dit.contains("« Lieux »"), "{dit}");
        ranger(ici, &a_ranger(&["Le port"], "aucun")).unwrap();
        assert_eq!(
            liste(ici),
            "La liste de Calque : 4 sujets, 3 dossiers.\n\
             Sans dossier\n\
             - Le port (à voir\n\
             « Créatures »\n\
             - Le crabe (à voir\n\
             « Lieux »\n\
             - La plage (à voir\n\
             « Archives »\n\
             - Un vieil essai (à voir"
        );
        // Sorti en entier, un dossier disparaît.
        ranger(ici, &a_ranger(&["Archives", "Créatures", "Lieux"], "aucun")).unwrap();
        assert!(bibliotheque::lire(ici).rayons().is_empty());
    }

    #[test]
    fn une_demande_incomplete_dit_ce_qui_existe_et_ne_change_rien() {
        let racine = livrables(&[("La plage", "Lieux"), ("Le port", "")]);
        let ici = racine.path();
        for (voulu, dit) in [
            (a_ranger(&["Le port"], ""), "Il y a déjà « Lieux »."),
            (
                a_ranger(&[], "Lieux"),
                "Les sujets : « La plage » et « Le port ».",
            ),
            (
                a_ranger(&["Le port", "Le crabe"], "Lieux"),
                "« Le crabe » n'est ni un sujet ni un dossier",
            ),
            (a_ranger(&["Le port"], &"a".repeat(41)), "trop long"),
        ] {
            let erreur = ranger(ici, &voulu).unwrap_err();
            assert!(erreur.contains(dit), "{erreur}");
        }
        assert_eq!(bibliotheque::lire(ici).sans_rayon().count(), 1);
        assert!(!ici.join(crate::rayons::FICHIER).exists());
    }

    #[test]
    fn un_livrable_dit_ou_il_se_pose() {
        let racine = livrables(&[("La plage", "Lieux"), ("Le port", "")]);
        let biblio = bibliotheque::lire(racine.path());
        assert_eq!(ou_est(&biblio, "la-plage"), ", dans le dossier « Lieux »");
        assert_eq!(ou_est(&biblio, "le-port"), ", tout en haut, sans dossier");
        let sans = livrables(&[("Le port", "")]);
        assert_eq!(ou_est(&bibliotheque::lire(sans.path()), "le-port"), "");
    }
}
