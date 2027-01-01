//! Les commandes de la liste de gauche : `--rangement` dit comment elle est rangée, `--ranger` la range,
//! dossiers et chantiers.

use super::enumerer;
use crate::bibliotheque::{self, Bibliotheque, Etat, Sujet, cle};
use crate::chantiers::{AUCUN, AUCUN_AVANT, Ligne, nom_de_chantier};
use crate::depot::Depot;
use crate::rayons::{Par, Rayons, cle_du_rayon, est_les_archives, nom_valable};
use crate::temps;
use jiff::Timestamp;
use std::path::Path;

/// Ce qu'il faut ranger, dans les mots de l'agent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ARanger {
    /// Des sujets, des chantiers, ou des dossiers entiers.
    pub quoi: Vec<String>,
    pub dossier: Option<String>,
    pub chantier: Option<String>,
    /// `--force` : la personne l'a demandé, son propre rangement peut changer.
    pub de_force: bool,
}

/// La liste telle que la personne la voit.
pub(super) fn montrer(biblio: &Bibliotheque, maintenant: Timestamp) -> String {
    let dire = |sujet: &Sujet| {
        let etat = match sujet.etat() {
            Etat::AVoir => "to see",
            Etat::Note => "with notes",
            Etat::Bon => "all good",
        };
        let quand = temps::long(sujet.date(), maintenant);
        let tenu = biblio.rayons.tenu(sujet).is_some()
            || (biblio.rayons.chantier_tenu(sujet)).is_some_and(|_| !biblio.est_archive(sujet));
        let par = if tenu { "; placed by the person" } else { "" };
        format!("- {} ({etat}; {quand}{par})", sujet.nom)
    };
    let ligne = |ligne: &Ligne| match ligne.chantier {
        None => dire(ligne.premier()),
        Some(nom) => {
            let sujets: String = (ligne.sujets.iter())
                .map(|sujet| format!("\n  {}", dire(sujet)))
                .collect();
            let combien = combien(ligne.sujets.len(), "subject");
            format!("- {nom} (workstream, {combien}){sujets}")
        }
    };
    let rayons = biblio.rayons();
    let libres: Vec<String> = biblio.sans_rayon().iter().map(ligne).collect();
    let chantiers = (biblio.lignes().iter())
        .filter(|ligne| ligne.chantier.is_some())
        .count();
    let mut parts = vec![format!(
        "Calque's list: {}, {}{}.",
        combien(biblio.sujets.len(), "subject"),
        combien(rayons.len(), "folder"),
        match chantiers {
            0 => String::new(),
            _ => format!(", {}", combien(chantiers, "workstream")),
        }
    )];
    if !libres.is_empty() {
        parts.push(format!("No folder\n{}", libres.join("\n")));
    }
    for rayon in &rayons {
        let lignes: Vec<String> = rayon.lignes.iter().map(ligne).collect();
        let lignes = if lignes.is_empty() {
            "(empty)".to_string()
        } else {
            lignes.join("\n")
        };
        parts.push(format!("“{}”\n{lignes}", rayon.nom));
    }
    if let Some(sujet) = biblio.sujets.first() {
        let nom = cite(&sujet.nom);
        parts.push(format!(
            "To organise: Calque.exe --ranger {nom} --dossier \"Folder name\"\n\
             To put together what serves one goal: Calque.exe --ranger {nom} --chantier \"The goal\""
        ));
    }
    parts.join("\n\n")
}

/// Range ce qui est nommé. Si un seul nom ne se trouve pas, ou si la personne a placé elle-même un des
/// sujets, rien ne bouge.
pub(super) fn ranger(livrables: &Path, voulu: &ARanger) -> Result<String, String> {
    let biblio = bibliotheque::lire(livrables);
    let rayons = biblio.rayons();
    let sujets = || enumerer(biblio.sujets.iter().map(|sujet| sujet.nom.as_str()));
    let dossiers = || enumerer(rayons.iter().map(|rayon| rayon.nom));
    if voulu.dossier.is_none() && voulu.chantier.is_none() {
        return Err(format!(
            "Say where: --dossier <name> or --chantier <name>, after the subjects. There is already {}. \
                “{AUCUN}” takes a subject out of its folder, or out of its workstream.",
            dossiers()
        ));
    }
    if voulu.quoi.is_empty() {
        return Err(format!(
            "Say what: --ranger <subject>, then --dossier <name> or --chantier <name>. The subjects: {}.",
            sujets()
        ));
    }
    let aucun = |nom: &str| [AUCUN, AUCUN_AVANT].contains(&cle(nom).as_str());
    // Un dossier et un chantier gardent le nom qu'ils ont déjà.
    let dossier = match &voulu.dossier {
        Some(nom) if aucun(nom) => Some(String::new()),
        Some(nom) => {
            let nom = nom_valable(nom)?;
            let deja = (rayons.iter()).find(|rayon| rayon.cle() == cle_du_rayon(&nom));
            Some(deja.map_or(nom, |rayon| rayon.nom.to_string()))
        }
        None => None,
    };
    let chantier = match &voulu.chantier {
        Some(nom) if aucun(nom) => Some(String::new()),
        Some(nom) => {
            let nom = nom_de_chantier(nom)?;
            let deja = biblio.chantier_connu(&nom).map(str::to_string);
            Some(deja.unwrap_or(nom))
        }
        None => None,
    };
    let mut seuls: Vec<&Sujet> = Vec::new();
    let mut entiers: Vec<(&str, Vec<&Sujet>)> = Vec::new();
    for quoi in &voulu.quoi {
        let rayon = (rayons.iter()).find(|rayon| rayon.cle() == cle_du_rayon(quoi));
        let mut membres = biblio.membres(quoi);
        if let Some(sujet) = biblio.nomme(quoi) {
            seuls.push(sujet);
        } else if let Some(rayon) = rayon.filter(|_| chantier.is_none()) {
            entiers.push((rayon.nom, rayon.sujets()));
        } else if !membres.is_empty() {
            // Changer de dossier ne ressort pas des archives les étapes qui y sont déjà.
            if dossier.is_some() && membres.iter().any(|sujet| !biblio.est_archive(sujet)) {
                membres.retain(|sujet| !biblio.est_archive(sujet));
            }
            seuls.extend(membres);
        } else if let Some(rayon) = rayon {
            return Err(format!(
                "Nothing moved: “{}” is a folder. Name the subjects that serve this goal: {}.",
                rayon.nom,
                enumerer(rayon.sujets().iter().map(|sujet| sujet.nom.as_str()))
            ));
        } else {
            return Err(format!(
                "Nothing moved: “{quoi}” is neither a subject, nor a workstream, nor a folder. The \
                    subjects: {}. The folders: {}.",
                sujets(),
                dossiers()
            ));
        }
    }
    let mut vus = Vec::new();
    seuls.retain(|sujet| {
        !vus.contains(&&sujet.cle) && {
            vus.push(&sujet.cle);
            true
        }
    });
    let entier = entiers.iter().flat_map(|(_, dedans)| dedans);
    let vises: Vec<&Sujet> = seuls.iter().chain(entier).copied().collect();
    if !voulu.de_force {
        let tenus = tenus(&biblio, &vises, dossier.as_deref(), chantier.as_deref());
        if !tenus.is_empty() {
            return Err(format!(
                "Nothing moved: the person arranged this themselves, and their choice stays.\n- {}\nOnly \
                    if they asked you for this change, run the same command again with --force.",
                tenus.join("\n- ")
            ));
        }
    }
    let par = if voulu.de_force {
        Par::Personne
    } else {
        Par::Agent
    };
    Rayons::changer(livrables, |rayons| {
        if let Some(nom) = &chantier {
            rayons.regrouper(&seuls, nom, par);
        }
        let Some(nom) = &dossier else {
            return;
        };
        for (ancien, dedans) in &entiers {
            if nom.is_empty() {
                rayons.enlever(ancien, dedans);
            } else {
                rayons.renommer(ancien, nom, dedans);
            }
        }
        if !seuls.is_empty() {
            rayons.ranger(&seuls, nom, par);
        }
    })
    .map_err(|erreur| format!("Nothing moved: {erreur}"))?;
    let dits = enumerer(vises.iter().map(|sujet| sujet.nom.as_str()));
    let mut dit = Vec::new();
    match chantier.as_deref() {
        None => {}
        Some("") => dit.push(format!("On its own, in no workstream: {dits}.")),
        Some(nom) => dit.push(format!("In the workstream “{nom}”: {dits}.")),
    }
    match dossier.as_deref() {
        None => {}
        Some("") => dit.push(format!("No folder: {dits}.")),
        Some(nom) => dit.push(format!("In the folder “{nom}”: {dits}.")),
    }
    let biblio = bibliotheque::lire(livrables);
    dit.extend(se_montrent_ailleurs(&biblio, &vises, dossier.as_deref()));
    Ok(dit.join("\n"))
}

/// Ce que la personne a placé elle-même, et que ce rangement déferait.
pub(super) fn tenus(
    biblio: &Bibliotheque,
    sujets: &[&Sujet],
    dossier: Option<&str>,
    chantier: Option<&str>,
) -> Vec<String> {
    let ailleurs = |ici: Option<&str>, vers: Option<&str>| {
        let (ici, vers) = (ici?, vers?);
        (cle_du_rayon(ici) != cle_du_rayon(vers)).then(|| ici.to_string())
    };
    let mut tenus = Vec::new();
    for sujet in sujets {
        let nom = &sujet.nom;
        match ailleurs(biblio.rayons.tenu(sujet), dossier) {
            Some(ici) if ici.is_empty() => tenus.push(format!("“{nom}” is outside the folders")),
            Some(ici) => tenus.push(format!("“{nom}” is in the folder “{ici}”")),
            None => {}
        }
        match ailleurs(biblio.rayons.chantier_tenu(sujet), chantier) {
            Some(ici) if ici.is_empty() => tenus.push(format!("“{nom}” is on its own")),
            Some(ici) => tenus.push(format!("“{nom}” is in the workstream “{ici}”")),
            None => {}
        }
    }
    tenus
}

/// Un chantier se montre d'un bloc : ranger un seul de ses sujets ne l'en détache pas.
fn se_montrent_ailleurs(
    biblio: &Bibliotheque,
    vises: &[&Sujet],
    dossier: Option<&str>,
) -> Vec<String> {
    let Some(voulu) = dossier else {
        return Vec::new();
    };
    (biblio.lignes().iter())
        .filter(|ligne| vises.iter().any(|sujet| ligne.contient(&sujet.cle)))
        .filter(|ligne| cle_du_rayon(ligne.rayon.unwrap_or_default()) != cle_du_rayon(voulu))
        .filter_map(|ligne| {
            let nom = ligne.chantier?;
            let ou = ligne.rayon.map_or_else(
                || "outside the folders".to_string(),
                |rayon| format!("in the folder “{rayon}”"),
            );
            let voulu = if voulu.is_empty() { AUCUN } else { voulu };
            Some(format!(
                "But the workstream “{nom}” stays together, {ou}. To move all of it: Calque.exe --ranger {} \
                    --dossier {}",
                designer(biblio, ligne),
                cite(voulu)
            ))
        })
        .collect()
}

/// Un nom, tel qu'on l'écrit dans une commande.
pub(super) fn cite(nom: &str) -> String {
    format!("\"{}\"", nom.replace('"', " "))
}

/// Ce qui désigne une ligne entière dans une commande : son chantier, ou chacun de ses sujets quand ce nom
/// est aussi celui d'un sujet ou d'un dossier.
pub(super) fn designer(biblio: &Bibliotheque, ligne: &Ligne) -> String {
    let libre = |nom: &&str| {
        biblio.nomme(nom).is_none()
            && !(biblio.rayons().iter()).any(|rayon| rayon.cle() == cle_du_rayon(nom))
    };
    match ligne.chantier.filter(libre) {
        Some(nom) => cite(nom),
        None => {
            let sujets = ligne.sujets.iter().map(|sujet| cite(&sujet.nom));
            sujets.collect::<Vec<_>>().join(" ")
        }
    }
}

/// Où se pose un sujet dans la liste, une fois déposé.
pub(super) fn ou_est(biblio: &Bibliotheque, sujet: &str) -> String {
    let ligne = (biblio.nomme(sujet)).and_then(|sujet| biblio.ligne_de(&sujet.cle));
    let rayon = match ligne.as_ref().and_then(|ligne| ligne.rayon) {
        Some(nom) => format!(", in the folder “{nom}”"),
        None if biblio.rayons().is_empty() => String::new(),
        None => ", at the very top, with no folder".to_string(),
    };
    match ligne.and_then(|ligne| ligne.chantier) {
        Some(nom) => format!("{rayon}, in the workstream “{nom}”"),
        None => rayon,
    }
}

/// Ce que cette livraison vient d'envoyer aux archives.
pub(super) fn remplaces(biblio: &Bibliotheque, depot: &Depot) -> String {
    let partis: Vec<&str> = (depot.remplace.iter())
        .filter_map(|nom| biblio.nomme(nom))
        .filter(|sujet| biblio.est_archive(sujet))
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
    let voisins: Vec<String> = (rayon.sujets().into_iter())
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
            ..ARanger::default()
        }
    }

    fn a_regrouper(quoi: &[&str], chantier: &str) -> ARanger {
        ARanger {
            chantier: Some(chantier.to_string()),
            ..a_ranger(quoi, "")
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
                "“Le crabe” is neither a subject, nor a workstream, nor a folder",
            ),
            (a_ranger(&["Le port"], &"a".repeat(41)), "too long"),
        ] {
            let erreur = ranger(ici, &voulu).unwrap_err();
            assert!(erreur.contains(dit), "{erreur}");
        }
        assert_eq!(bibliotheque::lire(ici).sans_rayon().len(), 1);
        assert!(!ici.join(crate::rayons::FICHIER).exists());
    }

    /// Range comme la personne le fait à la souris.
    fn a_la_souris(ici: &Path, geste: impl FnOnce(&mut Rayons, &Bibliotheque)) {
        let biblio = bibliotheque::lire(ici);
        Rayons::changer(ici, |rayons| geste(rayons, &biblio)).unwrap();
    }

    #[test]
    fn un_agent_regroupe_ce_qui_sert_le_meme_but() {
        let racine = livrables(&[
            ("Essai 1", "Combat"),
            ("Essai 2", "Combat"),
            ("Essai 3", "Lieux"),
            ("Le port", "Lieux"),
        ]);
        let ici = racine.path();
        let dit = ranger(ici, &a_regrouper(&["Essai 1", "essai 2"], "Les coups"));
        assert_eq!(
            dit,
            Ok("In the workstream “Les coups”: “Essai 1” and “Essai 2”.".to_string())
        );
        // Le nom qu'il a déjà, même écrit autrement ; et deux chantiers n'en font plus qu'un.
        ranger(ici, &a_regrouper(&["Essai 3"], "Frapper")).unwrap();
        let dit = ranger(ici, &a_regrouper(&["frapper"], "LES COUP")).unwrap();
        assert_eq!(dit, "In the workstream “Les coups”: “Essai 3”.");
        assert_eq!(
            liste(ici),
            "Calque's list: 4 subjects, 2 folders, 1 workstream.\n\
             “Combat”\n\
             - Les coups (workstream, 3 subjects)\n\
             \u{20} - Essai 1 (to see\n\
             \u{20} - Essai 2 (to see\n\
             \u{20} - Essai 3 (to see\n\
             “Lieux”\n\
             - Le port (to see"
        );
        // Un seul ne s'en détache pas : la réponse dit comment emmener le tout.
        let dit = ranger(ici, &a_ranger(&["Essai 3"], "Lieux")).unwrap();
        let tout = "Calque.exe --ranger \"Les coups\" --dossier \"Lieux\"";
        assert!(
            dit.contains("stays together, in the folder “Combat”"),
            "{dit}"
        );
        assert!(dit.ends_with(tout), "{dit}");
        let dit = ranger(ici, &a_ranger(&["Les coups"], "Lieux")).unwrap();
        assert!(!dit.contains("stays together"), "{dit}");
        assert_eq!(bibliotheque::lire(ici).rayons().len(), 1);
        // Archivé, un sujet en sort. « none » le laisse seul.
        ranger(ici, &a_ranger(&["Essai 1"], "Archives")).unwrap();
        ranger(ici, &a_regrouper(&["Essai 2"], "none")).unwrap();
        let biblio = bibliotheque::lire(ici);
        assert!(biblio.lignes().iter().all(|ligne| ligne.chantier.is_none()));
        // Un dossier n'est pas un but.
        let dit = ranger(ici, &a_regrouper(&["Lieux"], "Marcher")).unwrap_err();
        assert!(dit.contains("“Lieux” is a folder"), "{dit}");
        assert!(ranger(ici, &a_regrouper(&["Le port"], "Archives")).is_err());
    }

    #[test]
    fn le_choix_de_la_personne_resiste_a_un_agent() {
        let racine = livrables(&[
            ("La plage", "Lieux"),
            ("Le port", "Lieux"),
            ("Le crabe", "Monstres"),
        ]);
        let ici = racine.path();
        ranger(ici, &a_regrouper(&["Le port", "Le crabe"], "Pêcher")).unwrap();
        a_la_souris(ici, |rayons, biblio| {
            let plage = biblio.sujet("la-plage").unwrap();
            rayons.ranger(&[plage], "Vacances", Par::Personne);
            let sur = biblio.ligne_de("le-port").unwrap();
            rayons.poser_sur_un_chantier(plage, &sur);
            rayons.ranger(&[plage], "Vacances", Par::Personne);
        });
        let avant = std::fs::read_to_string(ici.join(crate::rayons::FICHIER)).unwrap();
        for (voulu, dit) in [
            (
                a_ranger(&["La plage"], "Lieux"),
                "“La plage” is in the folder “Vacances”",
            ),
            (
                a_ranger(&["La plage"], "Archives"),
                "“La plage” is in the folder “Vacances”",
            ),
            (
                a_ranger(&["La plage"], "none"),
                "“La plage” is in the folder “Vacances”",
            ),
            // Ni en renommant tout le dossier, ni avec d'autres.
            (
                a_ranger(&["Vacances"], "Lieux"),
                "“La plage” is in the folder “Vacances”",
            ),
            (a_ranger(&["Le crabe", "La plage"], "Lieux"), "“La plage”"),
            (
                a_regrouper(&["La plage"], "Nager"),
                "“La plage” is in the workstream “Pêcher”",
            ),
            (
                a_regrouper(&["Pêcher"], "Nager"),
                "“La plage” is in the workstream “Pêcher”",
            ),
        ] {
            let erreur = ranger(ici, &voulu).unwrap_err();
            assert!(erreur.starts_with("Nothing moved: the person"), "{erreur}");
            assert!(
                erreur.contains(dit) && erreur.contains("--force"),
                "{erreur}"
            );
        }
        let apres = std::fs::read_to_string(ici.join(crate::rayons::FICHIER)).unwrap();
        assert_eq!(avant, apres, "un refus ne change rien");
        let liste = montrer(&bibliotheque::lire(ici), Timestamp::now());
        assert!(liste.contains("; placed by the person)"), "{liste}");
        // Une livraison qui dit la remplacer ne l'archive pas non plus, et l'agent le lit.
        let source = tempfile::tempdir().unwrap();
        let json = serde_json::json!({
            "sujet": "La baie", "fil": "Agent", "chantier": "La baie", "remplace": "La plage",
            "vues": [{ "vue": "fiche", "texte": "Ici." }],
        });
        std::fs::write(source.path().join("depot.json"), json.to_string()).unwrap();
        let deposer = super::super::Commande::Deposer(source.path().into());
        let dit = super::super::faire(&deposer, ici).unwrap();
        assert!(
            dit.contains("“La plage” stays where it is: the person"),
            "{dit}"
        );
        assert!(!dit.contains("In the archives"), "{dit}");
        // Redire le même choix n'est pas le défaire : il reste à elle.
        ranger(ici, &a_ranger(&["La plage"], "vacance")).unwrap();
        assert!(ranger(ici, &a_ranger(&["La plage"], "Lieux")).is_err());
        // Elle l'a demandé : le sujet bouge, et cette place devient son choix.
        let force = ARanger {
            de_force: true,
            ..a_ranger(&["La plage"], "Lieux")
        };
        ranger(ici, &force).unwrap();
        let biblio = bibliotheque::lire(ici);
        assert_eq!(
            biblio.rayon_de(biblio.sujet("la-plage").unwrap()),
            Some("Lieux")
        );
        assert!(ranger(ici, &a_ranger(&["La plage"], "Vacances")).is_err());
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
                    "sujet": "La baie", "fil": "Agent", "dossier": "lieu", "chantier": "La côte",
                    "remplace": remplace,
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
