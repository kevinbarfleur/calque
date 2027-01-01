//! `--revue` : ce qu'il faut savoir pour remettre la liste en ordre. L'agent qui coordonne les autres la
//! passe de temps en temps : chacun range sa livraison, lui voit l'ensemble.

use super::rangement::combien;
use super::regroupement::{a_regrouper, dans_son_chantier};
use crate::bibliotheque::{Bibliotheque, DepotLu, Etat, Sujet};
use crate::chantiers::Ligne;
use crate::depot::{Element, Genre};
use crate::rayons::est_les_archives;
use crate::systeme;
use crate::temps;
use jiff::{SignedDuration, Timestamp};
use std::path::Path;

/// Un programme peut arriver un peu après sa livraison sans que la livraison soit vieille.
const MARGE: SignedDuration = SignedDuration::from_hours(1);
/// À partir de combien de livraisons sans rien à jouer il faut se demander pourquoi.
const SANS_JOUER: usize = 5;

pub(super) fn passer(biblio: &Bibliotheque, maintenant: Timestamp) -> String {
    let quand = |date: Timestamp| temps::court(date, maintenant);
    let rayons = biblio.rayons();
    let (archives, montres): (Vec<_>, Vec<_>) =
        (rayons.iter()).partition(|rayon| est_les_archives(rayon.nom));
    let libres = biblio.sans_rayon();
    let ranges: usize = archives.iter().map(|rayon| rayon.lignes.len()).sum();
    let mut parts = vec![format!(
        "Calque's review: {}, {ranges} of them in the archives.",
        combien(biblio.sujets.len(), "subject")
    )];

    let visibles = || (montres.iter().flat_map(|rayon| &rayon.lignes)).chain(&libres);
    let mut a_reprendre: Vec<String> = visibles()
        .flat_map(|ligne| &ligne.sujets)
        .flat_map(|sujet| {
            (ce_qui_cloche(sujet, &quand).into_iter())
                .map(|probleme| format!("- “{}”: {probleme}", sujet.nom))
        })
        .collect();
    a_reprendre.extend(rien_a_jouer(biblio, &quand));
    if !a_reprendre.is_empty() {
        parts.push(format!("To fix\n{}", a_reprendre.join("\n")));
    }
    let a_regrouper = a_regrouper(biblio, maintenant);
    if !a_regrouper.is_empty() {
        parts.push(format!(
            "Workstreams and folders\n- {}",
            a_regrouper.join("\n- ")
        ));
    }

    let decrire = |ligne: &Ligne, sujet: &Sujet| {
        let vues: Vec<String> = (sujet.vues(None).iter())
            .map(|vue| {
                let depot = &vue.depot.depot;
                format!(
                    "  {}, {}, by {}: {}",
                    vue.genre.cle(),
                    quand(vue.depot.date),
                    depot.fil,
                    if depot.titre.is_empty() {
                        "untitled"
                    } else {
                        &depot.titre
                    }
                )
            })
            .collect();
        let nom = dans_son_chantier(ligne, sujet);
        format!("- {nom}\n{}", vues.join("\n"))
    };
    let toutes = |lignes: &[Ligne]| {
        let sujets = (lignes.iter())
            .flat_map(|ligne| ligne.sujets.iter().map(|sujet| decrire(ligne, sujet)));
        sujets.collect::<Vec<_>>().join("\n")
    };
    if !libres.is_empty() {
        parts.push(format!("No folder\n{}", toutes(&libres)));
    }
    for rayon in montres.iter().filter(|rayon| !rayon.lignes.is_empty()) {
        parts.push(format!("“{}”\n{}", rayon.nom, toutes(&rayon.lignes)));
    }
    parts.push(
        "For each subject: is it still true, and is it still useful? If not, \
            --ranger <subject> --dossier Archives. Nothing is erased."
            .to_string(),
    );
    parts.join("\n\n")
}

/// Ce qu'un sujet montre, et qui ne va plus.
fn ce_qui_cloche(sujet: &Sujet, quand: &impl Fn(Timestamp) -> String) -> Vec<String> {
    let mut dits = Vec::new();
    for vue in sujet.vues(None) {
        if !matches!(vue.genre, Genre::Jouer | Genre::Programme) {
            continue;
        }
        let mut etats: Vec<String> = (vue.elements.iter())
            .filter_map(|element| etat_du_programme(vue.depot, element, quand))
            .collect();
        etats.dedup();
        dits.extend(etats);
    }
    if sujet.etat() == Etat::Note {
        dits.push(format!(
            "a note is waiting for a follow-up (--notes \"{}\")",
            sujet.nom
        ));
    }
    dits
}

fn etat_du_programme(
    depot: &DepotLu,
    element: &Element,
    quand: &impl Fn(Timestamp) -> String,
) -> Option<String> {
    let Some(programme) = systeme::trouver_programme(&depot.dossier, &element.programme) else {
        let voulu = element
            .programme
            .first()
            .map_or("its program", String::as_str);
        return Some(format!("no longer opens, {voulu} is missing"));
    };
    if programme.starts_with(&depot.dossier) {
        return None;
    }
    let change = change_le(&programme)?;
    (change > depot.date + MARGE).then(|| {
        format!(
            "its program changed ({}) after the delivery ({}), which describes the old one",
            quand(change),
            quand(depot.date)
        )
    })
}

fn change_le(fichier: &Path) -> Option<Timestamp> {
    Timestamp::try_from(fichier.metadata().ok()?.modified().ok()?).ok()
}

/// Le jeu ne se joue plus dans Calque : le plus souvent, il a changé de forme et personne n'a refait ses
/// départs.
fn rien_a_jouer(biblio: &Bibliotheque, quand: &impl Fn(Timestamp) -> String) -> Option<String> {
    let depots = || biblio.sujets.iter().flat_map(|sujet| &sujet.depots);
    let dernier = depots()
        .filter(|depot| depot.depot.vues.iter().any(|vue| vue.genre == Genre::Jouer))
        .map(|depot| depot.date)
        .max()?;
    let depuis = depots().filter(|depot| depot.date > dernier).count();
    (depuis >= SANS_JOUER).then(|| {
        format!(
            "- Nothing new to play for {}: {depuis} deliveries came without a “jouer” view",
            quand(dernier)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bibliotheque;

    #[test]
    fn la_revue_dit_ce_qui_cloche_et_ce_que_montre_chaque_sujet() {
        let racine = tempfile::tempdir().unwrap();
        let ici = racine.path();
        let jeu = ici.join("Jeu.exe");
        std::fs::write(&jeu, "MZ").unwrap();
        let livrer = |sujet: &str, heure: u32, dossier: &str, vue: serde_json::Value| {
            let depot = (ici.join("livrables").join(bibliotheque::cle(sujet)))
                .join(format!("2026-12-24-{heure:02}00-agent"));
            std::fs::create_dir_all(&depot).unwrap();
            let json = serde_json::json!({
                "sujet": sujet, "fil": "Agent", "dossier": dossier, "titre": "Un essai",
                "date": format!("2026-12-24T{heure:02}:00:00Z"), "vues": [vue],
            });
            std::fs::write(depot.join("depot.json"), json.to_string()).unwrap();
        };
        let jouer = |programme: &str| serde_json::json!({ "vue": "jouer", "programme": programme });
        let page = serde_json::json!({ "vue": "page", "adresse": "https://exemple.fr" });
        livrer("Le vieux combat", 1, "Combat", jouer("perdu/Jeu.exe"));
        livrer("Le combat", 2, "Combat", jouer(jeu.to_str().unwrap()));
        livrer("Le brouillon", 3, "Archives", jouer("perdu/Jeu.exe"));
        for heure in 4..8 {
            livrer("Les règles", heure, "", page.clone());
        }
        let maintenant: Timestamp = "2026-12-24T09:00:00Z".parse().unwrap();
        let revue = || passer(&bibliotheque::lire(&ici.join("livrables")), maintenant);
        let dit = revue();
        for attendu in [
            "Calque's review: 4 subjects, 1 of them in the archives.",
            "- “Le vieux combat”: no longer opens, perdu/Jeu.exe is missing",
            "- “Le combat”: its program changed",
            "No folder\n- Les règles\n  page, 2h, by Agent: Un essai",
            "“Combat”\n- Le combat\n  jouer, 7h, by Agent: Un essai",
        ] {
            assert!(dit.contains(attendu), "« {attendu} » manque dans :\n{dit}");
        }
        assert!(!dit.contains("Le brouillon"), "{dit}");
        assert!(!dit.contains("Nothing new to play"), "{dit}");
        livrer("Les règles", 8, "", page);
        let dit = revue();
        assert!(
            dit.contains("Nothing new to play for 6h: 5 deliveries"),
            "{dit}"
        );
    }
}
