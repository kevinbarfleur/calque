//! Ce que les commandes disent des chantiers : lequel proposer à une livraison qui n'en nomme pas, et ce
//! qui est à regrouper dans la liste. Chaque remarque donne la commande qui la corrige.

use super::rangement::{cite, combien, designer, tenus};
use crate::bibliotheque::{Bibliotheque, Sujet};
use crate::chantiers::{Ligne, meme_mot, mots, se_ressemblent};
use crate::depot::Depot;
use crate::rayons::{ARCHIVES, LONGUEUR, cle_du_rayon, est_les_archives};
use crate::temps;
use jiff::{SignedDuration, Timestamp};

/// Combien de chantiers se proposent à la fois.
const PROPOSES: usize = 8;
/// Au-delà, un dossier ne se lit plus d'un coup d'œil.
const LIGNES: usize = 7;
/// Un chantier sans livraison depuis ce temps est peut-être fini.
const ENDORMI: SignedDuration = SignedDuration::from_hours(7 * 24);

/// Un but que quelqu'un poursuit, et la ligne qui le montre.
struct EnCours<'a> {
    nom: &'a str,
    /// Quelqu'un l'a nommé. Sinon, c'est le nom de son seul sujet.
    nomme: bool,
    ligne: Ligne<'a>,
}

/// Tous les chantiers qui ne sont pas archivés, du plus récent au plus ancien. Un sujet sans chantier
/// compte sous son nom ; un sujet laissé seul exprès ne se propose à personne.
fn en_cours(biblio: &Bibliotheque) -> Vec<EnCours<'_>> {
    let mut vus = Vec::new();
    (biblio.lignes().into_iter())
        .filter(|ligne| !ligne.est_archivee())
        .filter_map(|ligne| {
            let sujet = ligne.premier();
            let donne = biblio.chantier_de(sujet);
            let nom = match (ligne.chantier, donne) {
                (Some(nom), _) => nom,
                (None, Some("")) => return None,
                (None, Some(nom)) => biblio.chantier_connu(nom).unwrap_or(nom),
                (None, None) => &sujet.nom,
            };
            let cle = cle_du_rayon(nom);
            (!vus.contains(&cle)).then(|| {
                vus.push(cle);
                EnCours {
                    nom,
                    nomme: ligne.chantier.is_some() || donne.is_some(),
                    ligne,
                }
            })
        })
        .collect()
}

/// À quel point les mots d'un sujet se retrouvent dans un chantier. Un mot que portent plusieurs de ses
/// sujets compte plus : « Essai 11 » va avec les dix autres essais.
fn mots_communs(sujet: &str, chantier: &EnCours) -> usize {
    let des_sujets = Vec::from_iter(chantier.ligne.sujets.iter().map(|sujet| mots(&sujet.nom)));
    let du_nom = mots(chantier.nom);
    (mots(sujet).iter())
        .map(|mot| {
            let ici = |autres: &std::collections::BTreeSet<String>| {
                autres.iter().any(|autre| meme_mot(mot, autre))
            };
            let porteurs = des_sujets.iter().filter(|mots| ici(mots)).count();
            match porteurs.max(usize::from(ici(&du_nom))) {
                0 => 0,
                1 => 2,
                _ => 3,
            }
        })
        .sum()
}

/// Les chantiers en cours, le plus ressemblant d'abord : des mots en commun, puis le même dossier, puis le
/// même fil. À égalité, le plus récent.
fn proches<'a>(biblio: &'a Bibliotheque, depot: &Depot) -> Vec<EnCours<'a>> {
    let mut proches = en_cours(biblio);
    proches.sort_by_cached_key(|chantier| {
        let dossier = (chantier.ligne.rayon)
            .is_some_and(|rayon| cle_du_rayon(rayon) == cle_du_rayon(&depot.dossier));
        let fil = (chantier.ligne.sujets.iter())
            .flat_map(|sujet| &sujet.depots)
            .any(|autre| cle_du_rayon(&autre.depot.fil) == cle_du_rayon(&depot.fil));
        let points =
            mots_communs(&depot.sujet, chantier) + 2 * usize::from(dossier) + usize::from(fil);
        std::cmp::Reverse(points)
    });
    proches
}

/// Ce qu'on répond à un nouveau sujet qui ne dit pas quel but il sert.
pub(super) fn lequel(biblio: &Bibliotheque, depot: &Depot) -> String {
    let debut = format!(
        "“chantier” is missing: “{}” is a new subject, and a new subject says which goal it serves.",
        depot.sujet
    );
    let nouveau = format!("\"chantier\": \"<the goal>\", {LONGUEUR} letters at most");
    let proches = proches(biblio, depot);
    let Some(premier) = proches.first() else {
        return format!("{debut} There is none yet, so name it: {nouveau}");
    };
    let lignes: String = (proches.iter().take(PROPOSES))
        .map(|EnCours { nom, ligne, .. }| {
            let ou = ligne
                .rayon
                .map_or_else(String::new, |rayon| format!(", in “{rayon}”"));
            let sujets = combien(ligne.sujets.len(), "subject");
            format!("\n  - “{nom}”{ou}, {sujets}")
        })
        .collect();
    let reste = match proches.len().saturating_sub(PROPOSES) {
        0 => String::new(),
        n => format!("\n  And {n} more: --rangement gives them all."),
    };
    let nom = serde_json::to_string(premier.nom).unwrap_or_default();
    format!(
        "{debut} In progress, the most alike first:{lignes}{reste}\n  The same goal? Take its name, \
            \"chantier\": {nom}. A new goal? Name it, {nouveau}"
    )
}

/// Un autre chantier que celui-ci, dont le nom dit sans doute la même chose.
pub(super) fn sosie<'a>(biblio: &'a Bibliotheque, nom: &str) -> Option<&'a str> {
    (en_cours(biblio).into_iter())
        .map(|chantier| chantier.nom)
        .find(|autre| cle_du_rayon(autre) != cle_du_rayon(nom) && se_ressemblent(nom, autre))
}

/// Une commande qui range, avec ce qu'il faut savoir si la personne avait placé ces sujets elle-même.
fn commande(
    biblio: &Bibliotheque,
    ligne: &Ligne,
    dossier: Option<&str>,
    chantier: Option<&str>,
) -> String {
    let vers = match (dossier, chantier) {
        (Some(nom), _) => format!("--dossier {}", cite(nom)),
        (_, nom) => format!("--chantier {}", cite(nom.unwrap_or_default())),
    };
    let commande = format!("Calque.exe --ranger {} {vers}", designer(biblio, ligne));
    if tenus(biblio, &ligne.sujets, dossier, chantier).is_empty() {
        commande
    } else {
        format!("{commande} --force (the person arranged this themselves: only if they agree)")
    }
}

/// « A » et « B » disent la même chose : le plus petit rejoint l'autre.
fn reunir(biblio: &Bibliotheque, un: &EnCours, autre: &EnCours) -> String {
    let (de, vers) = if un.ligne.sujets.len() > autre.ligne.sujets.len() {
        (autre, un)
    } else {
        (un, autre)
    };
    format!(
        "“{}” and “{}” look like the same goal. If they are: {}",
        de.nom,
        vers.nom,
        commande(biblio, &de.ligne, None, Some(vers.nom))
    )
}

/// Le but que sert sans doute un sujet qui n'en nomme pas : celui d'un chantier nommé qui a ses mots, sinon
/// le sien.
fn donner_un_but(biblio: &Bibliotheque, chantiers: &[EnCours], sans: &EnCours) -> String {
    let proche = (chantiers.iter())
        .filter(|autre| autre.nomme)
        .map(|autre| (mots_communs(sans.nom, autre), autre.nom))
        // À égalité, le plus récent : il est devant.
        .rev()
        .max_by_key(|(points, _)| *points)
        .filter(|(points, _)| *points > 2)
        .map_or(sans.nom, |(_, nom)| nom);
    let nom: String = proche.chars().take(LONGUEUR).collect();
    commande(biblio, &sans.ligne, None, Some(nom.trim_end()))
}

/// Les dossiers et leurs lignes, sans les archives.
fn dossiers<'a>(biblio: &'a Bibliotheque) -> Vec<(&'a str, Vec<Ligne<'a>>)> {
    (biblio.rayons().into_iter())
        .filter(|rayon| !est_les_archives(rayon.nom))
        .map(|rayon| (rayon.nom, rayon.lignes))
        .collect()
}

/// Après une livraison, ce qu'il y a à ranger juste autour : trois lignes au plus.
pub(super) fn autour(biblio: &Bibliotheque, sujet: &str) -> String {
    let ligne = (biblio.nomme(sujet)).and_then(|sujet| biblio.ligne_de(&sujet.cle));
    let Some(ligne) = ligne.filter(|ligne| !ligne.est_archivee()) else {
        return String::new();
    };
    let chantiers = en_cours(biblio);
    let mut dits = Vec::new();
    let ici = (chantiers.iter()).find(|autre| autre.ligne.contient(&ligne.premier().cle));
    if let Some(ici) = ici.filter(|ici| ici.nomme)
        && let Some(autre) = (chantiers.iter()).find(|autre| {
            cle_du_rayon(autre.nom) != cle_du_rayon(ici.nom) && se_ressemblent(ici.nom, autre.nom)
        })
    {
        dits.push(reunir(biblio, ici, autre));
    }
    let cle = |rayon: Option<&str>| rayon.map(cle_du_rayon);
    let voisines = |autre: &&EnCours| cle(autre.ligne.rayon) == cle(ligne.rayon);
    let combien_de_lignes = (biblio.lignes().iter())
        .filter(|autre| cle(autre.rayon) == cle(ligne.rayon))
        .count();
    if let Some(nom) = ligne.rayon
        && combien_de_lignes > LIGNES
    {
        dits.push(format!(
            "“{nom}” has {combien_de_lignes} lines, and {LIGNES} are read at a glance. What to group or \
                archive: Calque.exe --revue"
        ));
    }
    let sans = Vec::from_iter(chantiers.iter().filter(voisines).filter(|c| !c.nomme));
    if let Some(premier) = sans.first() {
        let autres = match sans.len() - 1 {
            0 => "has".to_string(),
            n => format!("and {n} more beside it have"),
        };
        dits.push(format!(
            "“{}” {autres} no workstream: {}",
            premier.nom,
            donner_un_but(biblio, &chantiers, premier)
        ));
    }
    dits.iter().map(|dit| format!("\nTo tidy: {dit}")).collect()
}

/// Tout ce qui est à regrouper dans la liste, pour la revue.
pub(super) fn a_regrouper(biblio: &Bibliotheque, maintenant: Timestamp) -> Vec<String> {
    let chantiers = en_cours(biblio);
    let mut dits = Vec::new();
    for (rang, un) in chantiers.iter().enumerate() {
        for autre in &chantiers[rang + 1..] {
            if un.nomme && autre.nomme && se_ressemblent(un.nom, autre.nom) {
                dits.push(reunir(biblio, un, autre));
            }
        }
    }
    for sans in chantiers.iter().filter(|chantier| !chantier.nomme) {
        dits.push(format!(
            "“{}” has no workstream. It serves the same goal as others, or its own: {}",
            sans.nom,
            donner_un_but(biblio, &chantiers, sans)
        ));
    }
    for chantier in chantiers.iter().filter(|chantier| chantier.nomme) {
        let dernier = chantier.ligne.premier().date();
        if maintenant.duration_since(dernier) > ENDORMI {
            dits.push(format!(
                "“{}” has had no delivery for {}. If the goal is reached or abandoned: {}",
                chantier.nom,
                temps::court(dernier, maintenant),
                commande(biblio, &chantier.ligne, Some(ARCHIVES), None)
            ));
        }
    }
    for (nom, lignes) in dossiers(biblio) {
        let Some(vieille) = lignes.last().filter(|_| lignes.len() > LIGNES) else {
            continue;
        };
        dits.push(format!(
            "“{nom}” has {} lines, and {LIGNES} are read at a glance. Group what serves the same goal \
                (--ranger \"<subject>\" \"<subject>\" --chantier \"<the goal>\"), or archive, starting with the \
                oldest: {}",
            lignes.len(),
            commande(biblio, vieille, Some(ARCHIVES), None)
        ));
    }
    dits
}

/// « Essai 4 (in “Le combat se sent”) » : un sujet, et le chantier où il se montre.
pub(super) fn dans_son_chantier(ligne: &Ligne, sujet: &Sujet) -> String {
    match ligne.chantier {
        Some(nom) => format!("{} (in “{nom}”)", sujet.nom),
        None => sujet.nom.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::Commande::{Deposer, Ranger, Revue, Verifier};
    use super::super::{ARanger, faire};
    use super::*;
    use crate::bibliotheque::{self, cle};
    use std::path::Path;
    use std::sync::LazyLock;

    /// Un livrable déjà là, arrivé il y a tant de jours. Ceux du même jour arrivent ensemble.
    fn livrer(racine: &Path, sujet: &str, jours: i64, dossier: &str, chantier: &str) {
        static MAINTENANT: LazyLock<Timestamp> = LazyLock::new(Timestamp::now);
        let date = *MAINTENANT - SignedDuration::from_hours(24 * jours + 1);
        let depot = (racine.join(cle(sujet))).join(format!("{}-agent", temps::pour_un_depot(date)));
        std::fs::create_dir_all(&depot).unwrap();
        let json = serde_json::json!({
            "sujet": sujet, "fil": "Agent", "dossier": dossier, "chantier": chantier,
            "date": date.to_string(), "vues": [{ "vue": "page", "adresse": "https://exemple.fr" }],
        });
        std::fs::write(depot.join("depot.json"), json.to_string()).unwrap();
    }

    fn essais() -> tempfile::TempDir {
        let racine = tempfile::tempdir().unwrap();
        for rang in 1..4 {
            let sujet = format!("Essai {rang}, le combat");
            livrer(racine.path(), &sujet, rang, "Combat", "Les moissons");
        }
        livrer(racine.path(), "Un essai de menu", 0, "Interfaces", "");
        livrer(racine.path(), "Les réglages", 2, "Interfaces", "Le menu");
        racine
    }

    /// Demande à Calque de vérifier, ou de déposer, une fiche.
    fn demander(
        ici: &Path,
        deposer: bool,
        sujet: &str,
        dossier: &str,
        chantier: &str,
    ) -> Result<String, String> {
        let source = tempfile::tempdir().unwrap();
        let mut json = serde_json::json!({
            "sujet": sujet, "fil": "Agent", "dossier": dossier,
            "vues": [{ "vue": "fiche", "texte": "Ici." }],
        });
        if !chantier.is_empty() {
            json["chantier"] = chantier.into();
        }
        std::fs::write(source.path().join("depot.json"), json.to_string()).unwrap();
        let commande = if deposer { Deposer } else { Verifier };
        faire(&commande(source.path().into()), ici)
    }

    fn ranger(ici: &Path, quoi: &str, chantier: &str) -> Result<String, String> {
        let voulu = ARanger {
            quoi: vec![quoi.to_string()],
            chantier: Some(chantier.to_string()),
            ..ARanger::default()
        };
        faire(&Ranger(voulu), ici)
    }

    /// Ces textes sont là, dans cet ordre.
    fn dans_l_ordre(dit: &str, attendus: &[&str]) {
        let mut reste = dit;
        for attendu in attendus {
            let (_, suite) = (reste.split_once(attendu)).unwrap_or_else(|| {
                panic!("« {attendu} » manque, ou vient trop tôt, dans :\n{dit}")
            });
            reste = suite;
        }
    }

    #[test]
    fn un_nouveau_sujet_sans_chantier_est_refuse_et_voit_les_siens() {
        let racine = essais();
        let ici = racine.path();
        for deposer in [false, true] {
            let dit = demander(ici, deposer, "Essai 11, le rythme", "Combat", "").unwrap_err();
            dans_l_ordre(
                &dit,
                &[
                    "“chantier” is missing",
                    "- “Les moissons”, in “Combat”, 3 subjects",
                    "- “Un essai de menu”, in “Interfaces”, 1 subject",
                    "- “Le menu”",
                    "\"chantier\": \"Les moissons\"",
                    "A new goal?",
                ],
            );
        }
        assert!(!ici.join("essai-11-le-rythme").exists());
        // Le même dossier et le même fil passent devant quand aucun mot ne se répond.
        let dit = demander(ici, false, "La police", "Interfaces", "").unwrap_err();
        assert!(!dit.contains("first:\n  - “Les moissons”"), "{dit}");
        // Le premier livrable de tous n'a rien à reprendre, mais nomme son but aussi.
        let vide = tempfile::tempdir().unwrap();
        let dit = demander(vide.path(), true, "Le port", "Lieux", "").unwrap_err();
        assert!(dit.contains("There is none yet, so name it"), "{dit}");
    }

    #[test]
    fn un_chantier_nomme_suffit_et_un_nom_trop_proche_se_dit() {
        let racine = essais();
        let ici = racine.path();
        let dit = demander(ici, true, "Essai 11, le rythme", "Combat", "les MOISSON").unwrap();
        let ou = "in the folder “Combat”, in the workstream “Les moissons”.";
        assert!(dit.contains(ou), "{dit}");
        assert!(!dit.contains("looks a lot like"), "{dit}");
        // Déjà rangé, il n'a rien à redire.
        assert!(demander(ici, true, "Essai 11, le rythme", "Combat", "").is_ok());
        let dit = demander(ici, false, "Le bilan", "Combat", "Des moissons fortes");
        assert!(!dit.unwrap().contains("looks a lot like"));
        ranger(ici, "Les réglages", "Le menu du jeu").unwrap();
        let dit = demander(ici, false, "Les touches", "Interfaces", "Menu de jeux").unwrap();
        assert!(
            dit.contains(
                "“Menu de jeux” is a new workstream, and looks a lot like “Le menu du jeu”"
            ),
            "{dit}"
        );
        for (nom, erreur) in [
            ("none", "is not a goal"),
            ("Archives", "a folder of the list"),
        ] {
            let dit = demander(ici, false, "Les touches", "Interfaces", nom).unwrap_err();
            assert!(dit.contains(erreur), "{dit}");
        }
        let dit = demander(ici, false, "Les touches", "", &"a".repeat(41)).unwrap_err();
        assert!(dit.contains("“chantier”: “aaa"), "{dit}");
    }

    #[test]
    fn un_chantier_choisi_dans_la_liste_ne_suit_pas_un_depot() {
        let racine = essais();
        let ici = racine.path();
        ranger(ici, "Un essai de menu", "Le menu").unwrap();
        let dit = demander(ici, true, "Un essai de menu", "Interfaces", "Autre chose").unwrap();
        assert!(
            dit.contains("is already in the workstream “Le menu”"),
            "{dit}"
        );
        assert!(dit.contains("in the workstream “Le menu”."), "{dit}");
    }

    #[test]
    fn deposer_finit_par_trois_lignes_au_plus() {
        let racine = essais();
        let ici = racine.path();
        for rang in 0..8 {
            livrer(ici, &format!("Plan {rang}"), 2, "Combat", "");
        }
        let dit = demander(ici, true, "Le poids", "Combat", "Les moissons fortes").unwrap();
        assert!(!dit.contains("look like the same goal"), "{dit}");
        ranger(ici, "Le poids", "La moisson").unwrap();
        ranger(ici, "Essai 1, le combat", "Les moissons du combat").unwrap();
        let dit = demander(ici, true, "Les coups", "Combat", "Moisson des combats").unwrap();
        let fin = Vec::from_iter(dit.lines().filter(|ligne| ligne.starts_with("To tidy: ")));
        assert_eq!(fin.len(), 3, "{dit}");
        assert!(dit.ends_with(fin[2]), "{dit}");
        dans_l_ordre(
            &dit,
            &[
                "“Moisson des combats” and “Les moissons du combat” look like the same goal",
                "--ranger \"Les coups\" --chantier \"Les moissons du combat\"",
                "“Combat” has 12 lines",
                "“Plan 0” and 7 more beside it have no workstream",
                "--ranger \"Plan 0\" --chantier \"Plan 0\"",
            ],
        );
        // Bien rangé tout autour, il n'y a rien à dire.
        let dit = demander(ici, true, "Le port", "Lieux", "Le port").unwrap();
        assert!(!dit.contains("To tidy"), "{dit}");
    }

    #[test]
    fn la_revue_donne_la_commande_qui_corrige() {
        let racine = essais();
        let ici = racine.path();
        livrer(ici, "Le vieux plan", 9, "Lieux", "Le vieux port");
        livrer(ici, "Essai 9, le duel", 3, "Combat", "La moisson du combat");
        livrer(
            ici,
            "Essai 8, la fuite",
            4,
            "Combat",
            "Les moissons de combat, ici",
        );
        livrer(ici, "Un brouillon", 30, "Archives", "");
        for but in ["Marcher", "Courir", "Sauter", "Nager", "Voler"] {
            livrer(ici, &format!("Pour {but}"), 2, "Combat", but);
        }
        let dit = faire(&Revue, ici).unwrap();
        for attendu in [
            "Workstreams and folders\n- ",
            "Calque.exe --ranger \"Essai 9, le duel\" --chantier \"Les moissons de combat, ici\"",
            "- “Un essai de menu” has no workstream.",
            "Calque.exe --ranger \"Un essai de menu\" --chantier \"Les moissons\"",
            "- “Le vieux port” has had no delivery for 9d.",
            "Calque.exe --ranger \"Le vieux plan\" --dossier \"Archives\"",
            "- “Combat” has 8 lines",
        ] {
            assert!(dit.contains(attendu), "« {attendu} » manque dans :\n{dit}");
        }
        assert!(!dit.contains("Un brouillon"), "{dit}");
        // Ce qu'elle propose se fait tel quel.
        ranger(ici, "Essai 9, le duel", "Les moissons de combat, ici").unwrap();
        let biblio = bibliotheque::lire(ici);
        let ligne = biblio.ligne_de("essai-9-le-duel").unwrap();
        assert_eq!(ligne.sujets.len(), 2);
    }
}
