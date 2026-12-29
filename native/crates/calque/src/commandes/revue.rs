//! `--revue` : ce qu'il faut savoir pour remettre la liste en ordre. L'agent qui coordonne les autres la
//! passe de temps en temps : chacun range sa livraison, lui voit l'ensemble.

use super::rangement::combien;
use crate::bibliotheque::{Bibliotheque, DepotLu, Etat, Sujet};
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
    let libres: Vec<&Sujet> = biblio.sans_rayon().collect();
    let ranges: usize = archives.iter().map(|rayon| rayon.sujets.len()).sum();
    let mut parts = vec![format!(
        "La revue de Calque : {}, dont {ranges} dans les archives.",
        combien(biblio.sujets.len(), "sujet")
    )];

    let visibles = || (montres.iter().flat_map(|rayon| &rayon.sujets)).chain(&libres);
    let mut a_reprendre: Vec<String> = visibles()
        .flat_map(|sujet| {
            (ce_qui_cloche(sujet, &quand).into_iter())
                .map(|probleme| format!("- « {} » : {probleme}", sujet.nom))
        })
        .collect();
    a_reprendre.extend(rien_a_jouer(biblio, &quand));
    if !a_reprendre.is_empty() {
        parts.push(format!("À reprendre\n{}", a_reprendre.join("\n")));
    }

    let decrire = |sujet: &Sujet| {
        let vues: Vec<String> = (sujet.vues(None).iter())
            .map(|vue| {
                let depot = &vue.depot.depot;
                format!(
                    "  {}, {}, par {} : {}",
                    vue.genre.cle(),
                    quand(vue.depot.date),
                    depot.fil,
                    if depot.titre.is_empty() {
                        "sans titre"
                    } else {
                        &depot.titre
                    }
                )
            })
            .collect();
        format!("- {}\n{}", sujet.nom, vues.join("\n"))
    };
    if !libres.is_empty() {
        let sujets: Vec<String> = libres.iter().map(|sujet| decrire(sujet)).collect();
        parts.push(format!("Sans dossier\n{}", sujets.join("\n")));
    }
    for rayon in montres.iter().filter(|rayon| !rayon.sujets.is_empty()) {
        let sujets: Vec<String> = rayon.sujets.iter().map(|sujet| decrire(sujet)).collect();
        parts.push(format!("« {} »\n{}", rayon.nom, sujets.join("\n")));
    }
    parts.push(
        "Pour chaque sujet : est-ce encore vrai, et est-ce que ça sert encore ? Sinon, \
         --ranger <sujet> --dossier Archives. Rien ne s'efface."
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
            "une note attend une suite (--notes \"{}\")",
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
            .map_or("son programme", String::as_str);
        return Some(format!("ne s'ouvre plus, il manque {voulu}"));
    };
    if programme.starts_with(&depot.dossier) {
        return None;
    }
    let change = change_le(&programme)?;
    (change > depot.date + MARGE).then(|| {
        format!(
            "son programme a changé ({}) depuis la livraison ({}), qui décrit l'ancien",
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
            "- Rien de nouveau à jouer depuis {} : {depuis} livraisons sont arrivées sans vue « jouer »",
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
            "La revue de Calque : 4 sujets, dont 1 dans les archives.",
            "- « Le vieux combat » : ne s'ouvre plus, il manque perdu/Jeu.exe",
            "- « Le combat » : son programme a changé",
            "Sans dossier\n- Les règles\n  page, 2 h, par Agent : Un essai",
            "« Combat »\n- Le combat\n  jouer, 7 h, par Agent : Un essai",
        ] {
            assert!(dit.contains(attendu), "« {attendu} » manque dans :\n{dit}");
        }
        assert!(!dit.contains("Le brouillon"), "{dit}");
        assert!(!dit.contains("Rien de nouveau à jouer"), "{dit}");
        livrer("Les règles", 8, "", page);
        let dit = revue();
        assert!(
            dit.contains("Rien de nouveau à jouer depuis 6 h : 5 livraisons"),
            "{dit}"
        );
    }
}
