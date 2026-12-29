//! Les commandes de la liste de gauche : `--rangement` dit comment elle est rangée, `--ranger` la range.

use super::enumerer;
use crate::bibliotheque::{self, Bibliotheque, Etat, Sujet, cle};
use crate::depot::Depot;
use crate::rayons::{Rayons, cle_du_rayon, est_les_archives, nom_valable};
use crate::temps;
use jiff::Timestamp;
use std::path::Path;

/// Ce qu'on écrit à la place d'un nom pour sortir un sujet de son dossier.
const AUCUN: &str = "none";
/// Son nom dans les versions d'avant la 1.3.
const AUCUN_AVANT: &str = "aucun";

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
            Etat::AVoir => "to see",
            Etat::Note => "with notes",
            Etat::Bon => "all good",
        };
        let quand = temps::long(sujet.date(), maintenant);
        format!("- {} ({etat}; {quand})", sujet.nom)
    };
    let rayons = biblio.rayons();
    let libres: Vec<String> = biblio.sans_rayon().map(ligne).collect();
    let mut parts = vec![format!(
        "Calque's list: {}, {}.",
        combien(biblio.sujets.len(), "subject"),
        combien(rayons.len(), "folder")
    )];
    if !libres.is_empty() {
        parts.push(format!("No folder\n{}", libres.join("\n")));
    }
    for rayon in &rayons {
        let sujets: Vec<String> = (rayon.sujets.iter()).map(|sujet| ligne(sujet)).collect();
        let sujets = if sujets.is_empty() {
            "(vide)".to_string()
        } else {
            sujets.join("\n")
        };
        parts.push(format!("“{}”\n{sujets}", rayon.nom));
    }
    if let Some(sujet) = biblio.sujets.first() {
        parts.push(format!(
            "To organise: Calque.exe --ranger \"{}\" --dossier \"Folder name\"",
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
            "Say where: --dossier <name>, after the subjects. There is already {}. “{AUCUN}” takes a \
                subject out of its folder.",
            dossiers()
        ));
    };
    if voulu.quoi.is_empty() {
        return Err(format!(
            "Say what: --ranger <subject> --dossier <name>. The subjects: {}.",
            sujets()
        ));
    }
    // Un dossier garde le nom qu'il a déjà.
    let nom = if [AUCUN, AUCUN_AVANT].contains(&cle(dossier).as_str()) {
        String::new()
    } else {
        let nom = nom_valable(dossier)?;
        let deja = (rayons.iter()).find(|rayon| rayon.cle() == cle_du_rayon(&nom));
        deja.map_or(nom, |rayon| rayon.nom.to_string())
    };
    let mut seuls: Vec<&Sujet> = Vec::new();
    let mut entiers: Vec<(&str, &[&Sujet])> = Vec::new();
    let mut dits: Vec<&str> = Vec::new();
    for quoi in &voulu.quoi {
        if let Some(sujet) = biblio.nomme(quoi) {
            seuls.push(sujet);
            dits.push(&sujet.nom);
        } else if let Some(rayon) = (rayons.iter()).find(|rayon| rayon.cle() == cle_du_rayon(quoi))
        {
            entiers.push((rayon.nom, &rayon.sujets));
            dits.extend(rayon.sujets.iter().map(|sujet| sujet.nom.as_str()));
        } else {
            return Err(format!(
                "Nothing moved: “{quoi}” is neither a subject nor a folder. The subjects: {}. The \
                    folders: {}.",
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
    .map_err(|erreur| format!("Nothing moved: {erreur}"))?;
    let dits = enumerer(dits.into_iter());
    Ok(if nom.is_empty() {
        format!("No folder: {dits}.")
    } else {
        format!("In the folder “{nom}”: {dits}.")
    })
}

/// Où se pose un sujet dans la liste, une fois déposé.
pub(super) fn ou_est(biblio: &Bibliotheque, sujet: &str) -> String {
    let rayon = biblio.nomme(sujet).and_then(|sujet| biblio.rayon_de(sujet));
    match rayon {
        Some(nom) => format!(", in the folder “{nom}”"),
        None if biblio.rayons().is_empty() => String::new(),
        None => ", at the very top, with no folder".to_string(),
    }
}

/// Ce que cette livraison vient d'envoyer aux archives.
pub(super) fn remplaces(biblio: &Bibliotheque, depot: &Depot) -> String {
    let partis: Vec<&str> = (depot.remplace.iter())
        .filter_map(|nom| biblio.nomme(nom))
        .filter(|sujet| biblio.rayon_de(sujet).is_some_and(est_les_archives))
        .map(|sujet| sujet.nom.as_str())
        .collect();
    if partis.is_empty() {
        return String::new();
    }
    format!("\nIn the archives: {}.", enumerer(partis.into_iter()))
}

/// Ce que la personne voit déjà à côté de cette livraison. L'agent ne le sait plus toujours : il le lit
/// au moment où il peut encore dire ce que son travail rend périmé.
pub(super) fn voisins(biblio: &Bibliotheque, depot: &Depot) -> Option<String> {
    let deja = biblio.nomme(&depot.sujet);
    let ou = (deja.and_then(|sujet| biblio.rayon_de(sujet)))
        .filter(|nom| !est_les_archives(nom))
        .unwrap_or(&depot.dossier);
    let rayons = biblio.rayons();
    let rayon = (rayons.iter())
        .find(|rayon| !ou.is_empty() && rayon.cle() == cle_du_rayon(ou))
        .filter(|rayon| !est_les_archives(rayon.nom))?;
    let voisins: Vec<String> = (rayon.sujets.iter())
        .filter(|sujet| deja.is_none_or(|deja| deja.cle != sujet.cle))
        .filter(|sujet| !depot.remplace.iter().any(|nom| cle(nom) == cle(&sujet.nom)))
        .map(|sujet| {
            let quand = temps::court(sujet.date(), Timestamp::now());
            let titre = sujet
                .depots
                .first()
                .map_or("", |lu| lu.depot.titre.as_str());
            match titre {
                "" => format!("\n  - {} ({quand})", sujet.nom),
                titre => format!("\n  - {} ({quand}): {titre}", sujet.nom),
            }
        })
        .collect();
    (!voisins.is_empty()).then(|| {
        format!(
            "in “{}”, the person also has this. What your work makes out of date is named in \
                “remplace”, and goes to the archives:{}",
            rayon.nom,
            voisins.concat()
        )
    })
}

pub(super) fn combien(nombre: usize, quoi: &str) -> String {
    match nombre {
        0 => format!("no {quoi}"),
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
            .take_while(|ligne| !ligne.starts_with("To organise"))
            .filter(|ligne| !ligne.is_empty())
            .map(|ligne| ligne.split(";").next().unwrap_or(ligne))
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
            Ok("In the folder “Lieux”: “La plage” and “Le port”.".to_string())
        );
        // Un dossier entier change de nom, et un dossier garde le sien s'il est écrit autrement.
        ranger(ici, &a_ranger(&["monstre"], "Créatures")).unwrap();
        let dit = ranger(ici, &a_ranger(&["un-vieil-essai"], "archive"));
        assert_eq!(
            dit,
            Ok("In the folder “Archives”: “Un vieil essai”.".to_string())
        );
        let dit = ranger(ici, &a_ranger(&["Le port"], "LIEU")).unwrap();
        assert!(dit.contains("“Lieux”"), "{dit}");
        ranger(ici, &a_ranger(&["Le port"], "aucun")).unwrap();
        assert_eq!(
            liste(ici),
            "Calque's list: 4 subjects, 3 folders.\n\
             No folder\n\
             - Le port (to see\n\
             “Créatures”\n\
             - Le crabe (to see\n\
             “Lieux”\n\
             - La plage (to see\n\
             “Archives”\n\
             - Un vieil essai (to see"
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
            (a_ranger(&["Le port"], ""), "There is already “Lieux”."),
            (
                a_ranger(&[], "Lieux"),
                "The subjects: “La plage” and “Le port”.",
            ),
            (
                a_ranger(&["Le port", "Le crabe"], "Lieux"),
                "“Le crabe” is neither a subject nor a folder",
            ),
            (a_ranger(&["Le port"], &"a".repeat(41)), "too long"),
        ] {
            let erreur = ranger(ici, &voulu).unwrap_err();
            assert!(erreur.contains(dit), "{erreur}");
        }
        assert_eq!(bibliotheque::lire(ici).sans_rayon().count(), 1);
        assert!(!ici.join(crate::rayons::FICHIER).exists());
    }

    #[test]
    fn un_agent_voit_ce_qu_il_y_a_a_cote_et_dit_ce_qu_il_remplace() {
        let racine = livrables(&[
            ("La plage", "Lieux"),
            ("Le port", "Lieux"),
            ("Le crabe", "Créatures"),
        ]);
        let ici = racine.path();
        let source = tempfile::tempdir().unwrap();
        let livrer =
            |remplace: &str, commande: fn(std::path::PathBuf) -> super::super::Commande| {
                let json = serde_json::json!({
                    "sujet": "La baie", "fil": "Agent", "dossier": "lieu", "remplace": remplace,
                    "vues": [{ "vue": "page", "adresse": "https://exemple.fr" }],
                });
                std::fs::write(source.path().join("depot.json"), json.to_string()).unwrap();
                super::super::faire(&commande(source.path().into()), ici)
            };
        use super::super::Commande::{Deposer, Verifier};
        let dit = livrer("la plage", Verifier).unwrap();
        assert!(
            dit.contains("in “Lieux”, the person also has this"),
            "{dit}"
        );
        assert!(dit.contains("- Le port ("), "{dit}");
        assert!(!dit.contains("- La plage ("), "{dit}");
        assert!(!dit.contains("- Le crabe ("), "{dit}");
        let dit = livrer("Le radeau", Verifier).unwrap_err();
        assert!(dit.contains("“Le radeau” is not a subject"), "{dit}");
        let dit = livrer("La baie", Verifier).unwrap_err();
        assert!(dit.contains("is the subject of this delivery"), "{dit}");
        let dit = livrer("la plage", Deposer).unwrap();
        assert!(dit.contains("In the archives: “La plage”."), "{dit}");
    }

    #[test]
    fn un_livrable_dit_ou_il_se_pose() {
        let racine = livrables(&[("La plage", "Lieux"), ("Le port", "")]);
        let biblio = bibliotheque::lire(racine.path());
        assert_eq!(ou_est(&biblio, "la-plage"), ", in the folder “Lieux”");
        assert_eq!(
            ou_est(&biblio, "le-port"),
            ", at the very top, with no folder"
        );
        let sans = livrables(&[("Le port", "")]);
        assert_eq!(ou_est(&bibliotheque::lire(sans.path()), "le-port"), "");
    }
}
