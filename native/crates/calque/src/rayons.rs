//! Les dossiers de la liste : quels sujets vont ensemble. C'est un classement, et rien d'autre : aucun
//! fichier ne change de place.
//!
//! Dans le code, un dossier de la liste s'appelle un rayon : « dossier » y désigne déjà ceux du disque.
//!
//! `dossiers.json`, à la racine des livrables, le retient. La personne le change à la souris, un agent
//! par `--ranger`. Un sujet que ce fichier ne cite pas va dans le dossier que nomme son dernier dépôt
//! (`dossier`, dans `depot.json`) : un agent qui livre range d'avance, et ce qu'on a rangé à la main ne
//! bouge plus. Sauf les archives : une nouvelle livraison en ressort son sujet, et une livraison qui dit
//! ce qu'elle remplace (`remplace`) y envoie l'ancien.

use crate::bibliotheque::{Bibliotheque, DepotLu, Sujet, cle};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const FICHIER: &str = "dossiers.json";
/// Le dossier de ce qui ne sert plus tous les jours : toujours le dernier, et replié.
pub const ARCHIVES: &str = "Archives";
/// Au-delà, un nom ne tient plus dans la liste.
const LONGUEUR: usize = 40;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rayon {
    /// Vide : ce qu'on a sorti de son dossier, et qu'un dépôt ne doit pas y remettre.
    pub nom: String,
    /// Les sujets, par le nom de leur dossier sur le disque.
    pub sujets: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rayons {
    dossiers: Vec<Rayon>,
    /// Le dernier dépôt de chaque sujet, quand on l'a archivé.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    archives: BTreeMap<String, String>,
    /// Quand on a rangé chaque sujet ailleurs que dans les archives : une livraison d'avant, qui disait le
    /// remplacer, ne l'y renvoie plus.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    ranges: BTreeMap<String, Timestamp>,
}

/// Un dossier tel que la liste le montre.
#[derive(Clone, Debug)]
pub struct RayonMontre<'a> {
    pub nom: &'a str,
    pub sujets: Vec<&'a Sujet>,
}

impl RayonMontre<'_> {
    pub fn cle(&self) -> String {
        cle_du_rayon(self.nom)
    }
}

/// Deux noms qui ne diffèrent que par un accent, une majuscule ou un pluriel désignent le même dossier :
/// deux agents qui écrivent « Son » et « Sons » rangent au même endroit.
pub fn cle_du_rayon(nom: &str) -> String {
    let au_singulier = |mot: &str| {
        let sans = mot.strip_suffix(['s', 'x']).filter(|sans| sans.len() > 2);
        sans.unwrap_or(mot).to_string()
    };
    let mots: Vec<String> = cle(nom).split('-').map(au_singulier).collect();
    match mots.join("-").as_str() {
        // Un nom écrit dans un autre alphabet.
        "" => nom.trim().to_lowercase(),
        "archived" => "archive".to_string(),
        cle => cle.to_string(),
    }
}

pub fn est_les_archives(nom: &str) -> bool {
    cle_du_rayon(nom) == "archive"
}

/// Le nom tel qu'on l'écrira, ou ce qui ne va pas.
pub fn nom_valable(nom: &str) -> Result<String, String> {
    let nom = nom.split_whitespace().collect::<Vec<_>>().join(" ");
    if nom.is_empty() {
        return Err("Un dossier a besoin d'un nom.".to_string());
    }
    if nom.chars().count() > LONGUEUR {
        return Err(format!(
            "« {nom} » est trop long pour la liste : {LONGUEUR} lettres au plus."
        ));
    }
    Ok(if est_les_archives(&nom) {
        ARCHIVES.to_string()
    } else {
        nom
    })
}

impl Rayons {
    /// Un fichier absent est un classement vide.
    pub fn lire(racine: &Path) -> Result<Self, String> {
        let texte = match std::fs::read_to_string(racine.join(FICHIER)) {
            Ok(texte) => texte,
            Err(erreur) if erreur.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(erreur) => return Err(format!("{FICHIER} : {erreur}")),
        };
        serde_json::from_str(texte.trim_start_matches('\u{feff}'))
            .map_err(|erreur| format!("{FICHIER} : {erreur}"))
    }

    /// Relit le fichier, le change et le réécrit : l'application et un agent peuvent ranger en même temps.
    /// Un fichier abîmé reste tel quel, pour que rien ne s'y perde.
    pub fn changer(racine: &Path, changement: impl FnOnce(&mut Self)) -> Result<Self, String> {
        let avant = Self::lire(racine)?;
        let mut rayons = avant.clone();
        changement(&mut rayons);
        if rayons != avant {
            (rayons.ecrire(racine))
                .map_err(|erreur| format!("{FICHIER} n'a pas pu être écrit : {erreur}"))?;
        }
        Ok(rayons)
    }

    /// À côté, puis à sa place : une coupure ne laisse jamais un fichier à moitié écrit.
    fn ecrire(&self, racine: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(racine)?;
        let provisoire = racine.join(FICHIER).with_extension("tmp");
        std::fs::write(&provisoire, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(provisoire, racine.join(FICHIER))
    }

    /// Le dossier choisi pour ce sujet. Un nom vide : on l'a sorti du sien.
    fn choisi(&self, sujet: &Sujet) -> Option<&str> {
        (self.dossiers.iter())
            .find(|rayon| rayon.sujets.contains(&sujet.cle))
            .map(|rayon| rayon.nom.as_str())
            .filter(|nom| !est_les_archives(nom) || !self.est_ressorti(sujet))
    }

    /// Une livraison est arrivée depuis qu'on l'a archivé.
    fn est_ressorti(&self, sujet: &Sujet) -> bool {
        (self.archives.get(&sujet.cle))
            .and_then(|vu| sujet.depots.iter().position(|depot| depot.cle == *vu))
            .is_some_and(|rang| rang > 0)
    }

    fn rayon(&mut self, nom: &str) -> &mut Rayon {
        let cle = cle_du_rayon(nom);
        let rang = (self.dossiers.iter()).position(|rayon| cle_du_rayon(&rayon.nom) == cle);
        let rang = rang.unwrap_or_else(|| {
            self.dossiers.push(Rayon {
                nom: nom.to_string(),
                sujets: Vec::new(),
            });
            self.dossiers.len() - 1
        });
        &mut self.dossiers[rang]
    }

    /// Met des sujets dans un dossier, créé s'il le faut. Un nom vide les en sort. Le dossier qu'ils
    /// laissent vide disparaît.
    pub fn ranger(&mut self, sujets: &[&Sujet], nom: &str) {
        self.dossiers.retain_mut(|rayon| {
            let avant = rayon.sujets.len();
            (rayon.sujets).retain(|cle| !sujets.iter().any(|sujet| sujet.cle == *cle));
            rayon.sujets.len() == avant || !rayon.sujets.is_empty()
        });
        self.mettre(sujets, nom);
    }

    fn mettre(&mut self, sujets: &[&Sujet], nom: &str) {
        let cles = sujets.iter().map(|sujet| sujet.cle.clone());
        self.rayon(nom).sujets.extend(cles);
        for sujet in sujets {
            match sujet.depots.first() {
                Some(dernier) if est_les_archives(nom) => {
                    (self.archives).insert(sujet.cle.clone(), dernier.cle.clone());
                    self.ranges.remove(&sujet.cle);
                }
                _ => {
                    self.archives.remove(&sujet.cle);
                    (self.ranges).insert(sujet.cle.clone(), Timestamp::now());
                }
            }
        }
    }

    /// Un dossier vide, qui attend ses sujets.
    pub fn creer(&mut self, nom: &str) {
        self.rayon(nom);
    }

    /// Change le nom d'un dossier. `montres` : ce qu'il montre, y compris ce qu'un dépôt y a rangé. S'il
    /// en existe déjà un de ce nom, les deux n'en font plus qu'un.
    pub fn renommer(&mut self, ancien: &str, nouveau: &str, montres: &[&Sujet]) {
        let ancien = cle_du_rayon(ancien);
        if ancien == cle_du_rayon(nouveau) {
            self.rayon(nouveau).nom = nouveau.to_string();
            return;
        }
        (self.dossiers).retain(|rayon| cle_du_rayon(&rayon.nom) != ancien);
        self.mettre(montres, nouveau);
    }

    /// Enlève un dossier. Ce qu'il montrait revient dans la liste, sans dossier.
    pub fn enlever(&mut self, nom: &str, montres: &[&Sujet]) {
        let cle = cle_du_rayon(nom);
        (self.dossiers).retain(|rayon| cle_du_rayon(&rayon.nom) != cle);
        if !montres.is_empty() {
            self.ranger(montres, "");
        }
    }
}

impl Bibliotheque {
    /// Le dossier d'un sujet dans la liste.
    pub fn rayon_de<'a>(&'a self, sujet: &'a Sujet) -> Option<&'a str> {
        if self.remplacant(sujet).is_some() {
            return Some(ARCHIVES);
        }
        (self.rayons.choisi(sujet))
            .or_else(|| demande(&sujet.depots))
            .filter(|nom| !nom.is_empty())
    }

    /// Le sujet qui a rendu celui-ci périmé. Il n'y en a plus dès qu'on livre de nouveau dans l'ancien, ou
    /// qu'on le range à la main.
    pub fn remplacant(&self, sujet: &Sujet) -> Option<&Sujet> {
        let range = self.rayons.ranges.get(&sujet.cle);
        let depuis = sujet
            .date()
            .max(range.copied().unwrap_or(Timestamp::UNIX_EPOCH));
        (self.sujets.iter().filter(|autre| autre.cle != sujet.cle)).find(|autre| {
            (autre.depots.iter())
                .take_while(|depot| depot.date > depuis)
                .flat_map(|depot| &depot.depot.remplace)
                .any(|nom| self.nomme(nom).is_some_and(|vise| vise.cle == sujet.cle))
        })
    }

    /// Les dossiers de la liste, dans l'ordre des noms, les archives en dernier. Leurs sujets : du plus
    /// récent au plus ancien.
    pub fn rayons(&self) -> Vec<RayonMontre<'_>> {
        let mut montres: Vec<RayonMontre> = (self.rayons.dossiers.iter())
            .filter(|rayon| !rayon.nom.is_empty())
            .map(|rayon| RayonMontre {
                nom: &rayon.nom,
                sujets: Vec::new(),
            })
            .collect();
        for sujet in &self.sujets {
            let Some(nom) = self.rayon_de(sujet) else {
                continue;
            };
            let cle = cle_du_rayon(nom);
            match montres.iter_mut().find(|montre| montre.cle() == cle) {
                Some(montre) => montre.sujets.push(sujet),
                None => montres.push(RayonMontre {
                    nom: if est_les_archives(nom) { ARCHIVES } else { nom },
                    sujets: vec![sujet],
                }),
            }
        }
        // Un dossier vide attend ses sujets. Un dossier que les siens ont quitté n'attend rien.
        montres.retain(|montre| {
            let quitte = |rayon: &&Rayon| rayon.nom == montre.nom && !rayon.sujets.is_empty();
            !montre.sujets.is_empty() || !self.rayons.dossiers.iter().any(|rayon| quitte(&rayon))
        });
        montres.sort_by_key(|montre| (est_les_archives(montre.nom), montre.cle()));
        montres
    }

    /// Les sujets qui ne sont dans aucun dossier.
    pub fn sans_rayon(&self) -> impl Iterator<Item = &Sujet> {
        (self.sujets.iter()).filter(|sujet| self.rayon_de(sujet).is_none())
    }
}

/// Le dossier que demandent les dépôts d'un sujet : le dernier à en nommer un. Un dépôt n'archive que
/// tant qu'il est le dernier.
fn demande(depots: &[DepotLu]) -> Option<&str> {
    (depots.iter().enumerate())
        .map(|(rang, depot)| (rang, depot.depot.dossier.as_str()))
        .find(|(rang, nom)| !nom.is_empty() && (*rang == 0 || !est_les_archives(nom)))
        .map(|(_, nom)| nom)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bibliotheque;

    /// Des sujets d'un dépôt chacun, avec le dossier que ce dépôt demande.
    fn livrables(sujets: &[(&str, &str)]) -> tempfile::TempDir {
        let racine = tempfile::tempdir().unwrap();
        for (sujet, dossier) in sujets {
            livrer(racine.path(), sujet, 20, dossier);
        }
        racine
    }

    /// Un dépôt, le 24 décembre à cette heure.
    fn livrer(racine: &Path, sujet: &str, heure: u32, dossier: &str) {
        let depot = (racine.join(cle(sujet))).join(format!("2026-12-24-{heure}00-agent"));
        std::fs::create_dir_all(&depot).unwrap();
        let json = serde_json::json!({
            "sujet": sujet, "fil": "Agent", "dossier": dossier,
            "date": format!("2026-12-24T{heure}:00:00Z"),
            "vues": [{ "vue": "page", "adresse": "https://exemple.fr" }],
        });
        std::fs::write(depot.join("depot.json"), json.to_string()).unwrap();
    }

    /// Change le classement de ces sujets, comme le fait la liste.
    fn changer(racine: &Path, noms: &[&str], changement: impl FnOnce(&mut Rayons, &[&Sujet])) {
        let biblio = bibliotheque::lire(racine);
        let sujets = Vec::from_iter(noms.iter().map(|nom| biblio.sujet(nom).unwrap()));
        Rayons::changer(racine, |rayons| changement(rayons, &sujets)).unwrap();
    }

    /// Chaque dossier et ses sujets, puis ce qui n'est dans aucun.
    fn liste(racine: &Path) -> Vec<(String, Vec<String>)> {
        let biblio = bibliotheque::lire(racine);
        let noms = |sujets: &mut dyn Iterator<Item = &Sujet>| {
            let mut noms: Vec<String> = sujets.map(|sujet| sujet.nom.clone()).collect();
            noms.sort();
            noms
        };
        let mut liste: Vec<(String, Vec<String>)> = (biblio.rayons().iter())
            .map(|rayon| {
                let sujets = noms(&mut rayon.sujets.iter().copied());
                (rayon.nom.to_string(), sujets)
            })
            .collect();
        liste.push((String::new(), noms(&mut biblio.sans_rayon())));
        liste
    }

    fn attendu(liste: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
        (liste.iter())
            .map(|(nom, sujets)| {
                let sujets = sujets.iter().map(|sujet| sujet.to_string()).collect();
                (nom.to_string(), sujets)
            })
            .collect()
    }

    #[test]
    fn un_depot_range_son_sujet_tant_que_personne_n_en_decide_autrement() {
        let racine = livrables(&[
            ("La plage", "Lieux"),
            ("Le port", "lieu"),
            ("Le crabe", "Créatures"),
            ("La vieille carte", "archivé"),
            ("Un essai", ""),
        ]);
        let ici = racine.path();
        assert_eq!(
            liste(ici),
            attendu(&[
                ("Créatures", &["Le crabe"]),
                ("Lieux", &["La plage", "Le port"]),
                ("Archives", &["La vieille carte"]),
                ("", &["Un essai"]),
            ])
        );
        // Rangé à la main, il ne bouge plus ; sorti, son dépôt ne l'y remet pas.
        changer(ici, &["le-port"], |rayons, sujets| {
            rayons.ranger(sujets, "À revoir");
        });
        changer(ici, &["le-crabe"], |rayons, sujets| {
            rayons.ranger(sujets, "");
        });
        assert_eq!(
            liste(ici),
            attendu(&[
                ("À revoir", &["Le port"]),
                ("Lieux", &["La plage"]),
                ("Archives", &["La vieille carte"]),
                ("", &["Le crabe", "Un essai"]),
            ])
        );
    }

    #[test]
    fn un_dossier_se_cree_se_renomme_et_s_enleve_sans_rien_perdre() {
        let racine = livrables(&[
            ("La plage", ""),
            ("Le port", "Endroits"),
            ("Le crabe", "Bêtes"),
        ]);
        let ici = racine.path();
        Rayons::changer(ici, |rayons| rayons.creer("Lieux")).unwrap();
        assert_eq!(liste(ici)[2], ("Lieux".to_string(), Vec::new()));
        changer(ici, &["la-plage"], |rayons, sujets| {
            rayons.ranger(sujets, "LIEUX");
        });
        // Les deux dossiers se rejoignent, avec ce que chacun montrait.
        changer(ici, &["le-port"], |rayons, sujets| {
            rayons.renommer("Endroits", "Lieux", sujets);
        });
        assert_eq!(
            liste(ici),
            attendu(&[
                ("Bêtes", &["Le crabe"]),
                ("Lieux", &["La plage", "Le port"]),
                ("", &[]),
            ])
        );
        // Une majuscule de plus suffit à changer un nom.
        let lieux = ["la-plage", "le-port"];
        changer(ici, &lieux, |rayons, sujets| {
            rayons.renommer("Lieux", "LIEUX", sujets);
        });
        assert_eq!(liste(ici)[1].0, "LIEUX");
        changer(ici, &lieux, |rayons, sujets| {
            rayons.enlever("lieux", sujets);
        });
        changer(ici, &["le-crabe"], |rayons, sujets| {
            rayons.enlever("Bêtes", sujets);
        });
        assert_eq!(
            liste(ici),
            attendu(&[("", &["La plage", "Le crabe", "Le port"])])
        );
    }

    #[test]
    fn un_dossier_qui_perd_son_dernier_sujet_disparait() {
        let racine = livrables(&[("La plage", ""), ("Le port", "")]);
        let ici = racine.path();
        changer(ici, &["la-plage"], |rayons, sujets| {
            rayons.ranger(sujets, "Lieux");
            rayons.creer("Idées");
            rayons.ranger(sujets, "Archives");
        });
        assert_eq!(
            liste(ici),
            attendu(&[
                ("Idées", &[]),
                ("Archives", &["La plage"]),
                ("", &["Le port"]),
            ])
        );
    }

    #[test]
    fn une_nouvelle_livraison_ressort_son_sujet_des_archives() {
        let racine = livrables(&[("La plage", ""), ("Le port", "Archives")]);
        let ici = racine.path();
        changer(ici, &["la-plage"], |rayons, sujets| {
            rayons.ranger(sujets, "Archives");
        });
        assert_eq!(
            liste(ici),
            attendu(&[("Archives", &["La plage", "Le port"]), ("", &[])])
        );
        livrer(ici, "La plage", 21, "Lieux");
        livrer(ici, "Le port", 21, "");
        // Les archives, que plus rien n'occupe, ne se montrent plus.
        assert_eq!(
            liste(ici),
            attendu(&[("Lieux", &["La plage"]), ("", &["Le port"])])
        );
        // Archivé de nouveau, il y reste. Sorti à la main, rien ne l'y remet.
        changer(ici, &["la-plage"], |rayons, sujets| {
            rayons.renommer("Lieux", "Archives", sujets);
        });
        assert_eq!(liste(ici)[0], ("Archives".into(), vec!["La plage".into()]));
        changer(ici, &["la-plage"], |rayons, sujets| {
            rayons.ranger(sujets, "");
        });
        assert_eq!(liste(ici), attendu(&[("", &["La plage", "Le port"])]));
    }

    #[test]
    fn une_livraison_archive_ce_qu_elle_remplace() {
        let racine = livrables(&[("La plage", "Lieux"), ("Le port", "Lieux")]);
        let ici = racine.path();
        // Même rangé à la main, avant.
        std::fs::write(
            ici.join(FICHIER),
            r#"{ "dossiers": [ { "nom": "Lieux", "sujets": ["la-plage"] } ] }"#,
        )
        .unwrap();
        livrer(ici, "La baie", 21, "Lieux");
        let fichier = ici.join("la-baie/2026-12-24-2100-agent/depot.json");
        let mut json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&fichier).unwrap()).unwrap();
        json["remplace"] = "la plage".into();
        std::fs::write(&fichier, json.to_string()).unwrap();
        let remplacee = attendu(&[
            ("Lieux", &["La baie", "Le port"]),
            ("Archives", &["La plage"]),
            ("", &[]),
        ]);
        let toutes = attendu(&[("Lieux", &["La baie", "La plage", "Le port"]), ("", &[])]);
        assert_eq!(liste(ici), remplacee);
        // Une nouvelle livraison l'en ressort.
        livrer(ici, "La plage", 22, "");
        assert_eq!(liste(ici), toutes);
        std::fs::remove_dir_all(ici.join("la-plage/2026-12-24-2200-agent")).unwrap();
        assert_eq!(liste(ici), remplacee);
        // La main de la personne aussi, et pour de bon.
        changer(ici, &["la-plage"], |rayons, sujets| {
            rayons.ranger(sujets, "Lieux");
        });
        assert_eq!(liste(ici), toutes);
    }

    #[test]
    fn un_classement_abime_reste_tel_quel_et_le_reste_se_lit() {
        let racine = livrables(&[("La plage", "Lieux")]);
        let ici = racine.path();
        std::fs::write(ici.join(FICHIER), "{ \"dossiers\": [").unwrap();
        let biblio = bibliotheque::lire(ici);
        assert_eq!(biblio.problemes.len(), 1);
        assert!(biblio.problemes[0].starts_with(FICHIER));
        assert_eq!(liste(ici)[0].0, "Lieux");
        assert!(Rayons::changer(ici, |rayons| rayons.creer("Idées")).is_err());
        assert_eq!(
            std::fs::read_to_string(ici.join(FICHIER)).unwrap(),
            "{ \"dossiers\": ["
        );
    }

    #[test]
    fn un_nom_se_nettoie_avant_de_servir() {
        assert_eq!(nom_valable("  Les   lieux "), Ok("Les lieux".to_string()));
        assert_eq!(nom_valable("Archivé"), Ok(ARCHIVES.to_string()));
        assert!(nom_valable(" ").is_err());
        assert!(nom_valable(&"a".repeat(41)).is_err());
        assert_eq!(cle_du_rayon("Les décors"), cle_du_rayon("LES DECOR"));
        assert_ne!(cle_du_rayon("Os"), cle_du_rayon("O"));
        assert_eq!(cle_du_rayon("敵"), "敵");
        assert_ne!(cle_du_rayon("敵"), cle_du_rayon(""));
    }
}
