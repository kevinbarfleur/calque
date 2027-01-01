//! Les chantiers : un but, et les sujets qui y mènent. Dans la liste, un chantier tient sur une ligne ; le
//! sujet livré en dernier est celui à regarder, les autres sont les étapes d'avant. Rien n'est supprimé.
//!
//! Le chantier d'un sujet est celui qu'on a choisi dans la liste (`dossiers.json`), sinon celui que nomme
//! son dernier dépôt à en nommer un (`chantier`, dans `depot.json`). Tant qu'il n'a qu'un sujet, il se
//! montre comme une ligne ordinaire, sous le nom de ce sujet.

use crate::bibliotheque::{Bibliotheque, Sujet};
use crate::rayons::{Par, Rayons, cle_du_rayon, est_les_archives, nom_valable};
use jiff::{SignedDuration, Timestamp};
use std::collections::{BTreeMap, BTreeSet};

/// Ce qu'on écrit à la place d'un nom pour laisser un sujet seul, ou sans dossier.
pub const AUCUN: &str = "none";
/// Son nom dans les versions d'avant la 1.3.
pub const AUCUN_AVANT: &str = "aucun";

/// « Now », en haut de la liste : combien de lignes quand tout est ouvert, et depuis combien de temps.
const RECENTES: usize = 5;
const RECENT: SignedDuration = SignedDuration::from_hours(3 * 24);
/// Ce qui attend sous un chantier, dans « Now » : au-delà, les dernières lignes se replient.
const SOUS_UN_CHANTIER: usize = 4;

/// Ce qui sépare le nom d'un chantier de la suite : « Le port : la nuit ». Les deux derniers sont le tiret
/// court et le tiret long.
const SEPARATIONS: [char; 6] = [':', ',', '·', '-', '\u{2013}', '\u{2014}'];

/// Deux noms de chantiers se ressemblent beaucoup à partir de là : trois mots sur quatre en commun.
const PRESQUE_PAREIL: f32 = 0.75;
/// Des mots qui ne disent rien du but.
const MOTS_VIDES: [&str; 18] = [
    "les", "des", "une", "aux", "sur", "par", "pour", "dans", "avec", "qui", "que", "the", "and",
    "for", "with", "from", "into", "our",
];

/// Une ligne de la liste : un chantier de plusieurs sujets, ou un sujet seul.
#[derive(Clone, Debug)]
pub struct Ligne<'a> {
    /// Le dossier où elle se range.
    pub rayon: Option<&'a str>,
    /// Le nom du chantier, dès que la ligne réunit deux sujets.
    pub chantier: Option<&'a str>,
    /// Du plus récent au plus ancien. Il y en a toujours un.
    pub sujets: Vec<&'a Sujet>,
}

impl<'a> Ligne<'a> {
    /// Le sujet à regarder : le dernier livré.
    pub fn premier(&self) -> &'a Sujet {
        self.sujets[0]
    }

    pub fn nom(&self) -> &'a str {
        self.chantier.unwrap_or(&self.premier().nom)
    }

    pub fn contient(&self, sujet: &str) -> bool {
        self.sujets.iter().any(|dedans| dedans.cle == sujet)
    }

    pub fn est_archivee(&self) -> bool {
        self.rayon.is_some_and(est_les_archives)
    }
}

/// Ne garde que certains sujets. Un chantier qui n'en a plus qu'un redevient une ligne ordinaire.
pub fn garder(lignes: &mut Vec<Ligne>, montre: impl Fn(&Sujet) -> bool) {
    lignes.retain_mut(|ligne| {
        ligne.sujets.retain(|sujet| montre(sujet));
        if ligne.sujets.len() < 2 {
            ligne.chantier = None;
        }
        !ligne.sujets.is_empty()
    });
}

/// « Now », le plus récent d'abord : tout ce qui attend encore d'être ouvert, quel que soit son âge, puis ce
/// qui a bougé depuis peu, s'il reste de la place. Jamais les archives.
pub fn recentes(
    mut lignes: Vec<Ligne<'_>>,
    maintenant: Timestamp,
    attend: impl Fn(&Sujet) -> bool,
) -> Vec<Ligne<'_>> {
    let attend = |ligne: &Ligne| ligne.sujets.iter().any(|sujet| attend(sujet));
    lignes.retain(|ligne| !ligne.est_archivee());
    let attendent = lignes.iter().filter(|ligne| attend(ligne)).count();
    let mut places = RECENTES.saturating_sub(attendent);
    lignes.retain(|ligne| {
        if attend(ligne) {
            return true;
        }
        let recente = maintenant.duration_since(ligne.premier().date()) <= RECENT;
        let montre = recente && places > 0;
        places -= usize::from(montre);
        montre
    });
    lignes
}

/// Ce qui attend sous un chantier, et se montre ligne par ligne, puis ce qui se replie derrière. Rien quand
/// la ligne du chantier suffit : il n'attend que le dernier livré, qu'elle ouvre.
pub fn en_attente<'a>(
    ligne: &Ligne<'a>,
    attend: impl Fn(&Sujet) -> bool,
) -> (Vec<&'a Sujet>, Vec<&'a Sujet>) {
    let mut montres: Vec<&Sujet> = (ligne.sujets.iter().copied())
        .filter(|sujet| attend(sujet))
        .collect();
    if let [seul] = montres[..]
        && seul.cle == ligne.premier().cle
    {
        return (Vec::new(), Vec::new());
    }
    let replies = if montres.len() > SOUS_UN_CHANTIER {
        montres.split_off(SOUS_UN_CHANTIER - 1)
    } else {
        Vec::new()
    };
    (montres, replies)
}

/// Le nom d'un sujet sous celui de son chantier, sans le redire : dans « Le port », « Le port : la nuit »
/// s'écrit « La nuit ». Seul le texte d'une ligne se raccourcit ainsi ; partout ailleurs, et pour qui
/// l'écoute, le nom reste entier.
pub fn nom_court(sujet: &str, chantier: &str) -> String {
    let cle = cle_du_rayon(chantier);
    // Un trait d'union entre deux lettres tient un mot : « Arc-en-ciel » n'est pas une suite de « Arc ».
    let separe = |ou: usize, signe: char| {
        let (avant, apres) = (&sujet[..ou], &sujet[ou + signe.len_utf8()..]);
        signe != '-'
            || avant.ends_with(char::is_whitespace)
            || apres.starts_with(char::is_whitespace)
    };
    let suite = (sujet.char_indices())
        .filter(|(ou, signe)| SEPARATIONS.contains(signe) && separe(*ou, *signe))
        .find(|(ou, _)| cle_du_rayon(&sujet[..*ou]) == cle)
        .map(|(ou, _)| {
            sujet[ou..].trim_start_matches(|lettre: char| {
                lettre.is_whitespace() || SEPARATIONS.contains(&lettre)
            })
        });
    // La majuscule se remet après un guillemet, et lettre par lettre : un accent ne se coupe pas.
    let majuscule = suite.and_then(|suite| {
        let (avant, reste) = suite.split_at(suite.find(char::is_alphanumeric)?);
        let mut lettres = reste.chars();
        let premiere = lettres.next()?.to_uppercase();
        Some(format!("{avant}{premiere}{}", lettres.as_str()))
    });
    majuscule.unwrap_or_else(|| sujet.to_string())
}

/// Le nom d'un chantier tel qu'on l'écrira, ou ce qui ne va pas.
pub fn nom_de_chantier(nom: &str) -> Result<String, String> {
    let nom = nom_valable(nom)?;
    if est_les_archives(&nom) {
        return Err(format!("“{nom}” is a folder of the list, not a goal."));
    }
    if [AUCUN, AUCUN_AVANT].contains(&cle_du_rayon(&nom).as_str()) {
        return Err(format!("“{nom}” is not a goal."));
    }
    Ok(nom)
}

impl Bibliotheque {
    /// Le chantier donné à ce sujet. Un nom vide : on l'a laissé seul, exprès. Rien : personne n'a encore
    /// dit quel but il sert.
    pub fn chantier_de<'a>(&'a self, sujet: &'a Sujet) -> Option<&'a str> {
        self.rayons.chantier_choisi(sujet).or_else(|| {
            (sujet.depots.iter())
                .map(|depot| depot.depot.chantier.as_str())
                .find(|nom| !nom.is_empty())
        })
    }

    /// Le nom de ce chantier, écrit comme la liste l'écrit déjà. Un sujet qui n'en a pas prête le sien.
    pub fn chantier_connu(&self, nom: &str) -> Option<&str> {
        let cle = cle_du_rayon(nom);
        self.nom_du_chantier(&cle, self.sujets.iter())
    }

    /// Son nom, choisi dans la liste, sinon écrit par un de ces sujets.
    fn nom_du_chantier<'a>(
        &'a self,
        cle: &str,
        sujets: impl Iterator<Item = &'a Sujet>,
    ) -> Option<&'a str> {
        self.rayons.nom_du_chantier(cle).or_else(|| {
            sujets
                .filter_map(|sujet| self.nomme_ce_chantier(sujet, cle))
                .min_by_key(|(quand, _)| *quand)
                .map(|(_, nom)| nom)
        })
    }

    /// Comment ce sujet écrit le nom de son chantier, et depuis quand. Le premier à l'avoir écrit donne le
    /// nom : une livraison qui l'écrit autrement ne le change pas.
    fn nomme_ce_chantier<'a>(
        &'a self,
        sujet: &'a Sujet,
        cle: &str,
    ) -> Option<(Timestamp, &'a str)> {
        let donne = self.chantier_de(sujet);
        let nom = donne.unwrap_or(&sujet.nom);
        if cle_du_rayon(nom) != cle {
            return None;
        }
        let ecrit = |nom: &str| donne.is_some() && !nom.is_empty() && cle_du_rayon(nom) == cle;
        (sujet.depots.iter().rev())
            .find(|depot| ecrit(&depot.depot.chantier))
            .map(|depot| (depot.date, depot.depot.chantier.as_str()))
            .or_else(|| Some((sujet.depots.last()?.date, nom)))
    }

    /// Tous les sujets de ce chantier, archivés compris. Un sujet qui n'en a pas rejoint celui qui porte son
    /// nom : c'est son but qu'on a nommé.
    pub fn membres(&self, chantier: &str) -> Vec<&Sujet> {
        let cle = cle_du_rayon(chantier);
        let mut nomme = false;
        let membres = Vec::from_iter(self.sujets.iter().filter(
            |sujet| match self.chantier_de(sujet) {
                Some("") => false,
                Some(nom) => {
                    let ici = cle_du_rayon(nom) == cle;
                    nomme |= ici;
                    ici
                }
                None => cle_du_rayon(&sujet.nom) == cle,
            },
        ));
        if nomme { membres } else { Vec::new() }
    }

    /// Toute la liste, ligne par ligne, de la plus récente à la plus ancienne.
    ///
    /// Un chantier se range dans le dossier de son sujet le plus récent à en avoir un, ou dans celui où la
    /// personne a mis l'un d'eux. Un sujet archivé n'y est plus, ni un sujet que la personne a mis dans un autre dossier.
    pub fn lignes(&self) -> Vec<Ligne<'_>> {
        let rayons = Vec::from_iter(self.sujets.iter().map(|sujet| self.rayon_propre(sujet)));
        let archive = |rang: &usize| rayons[*rang].is_some_and(est_les_archives);
        // Chaque chantier, et les rangs de ses sujets, archivés compris.
        let mut chantiers: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (rang, sujet) in self.sujets.iter().enumerate() {
            if let Some(nom) = self.chantier_de(sujet).filter(|nom| !nom.is_empty()) {
                chantiers.entry(cle_du_rayon(nom)).or_default().push(rang);
            }
        }
        if !chantiers.is_empty() {
            for (rang, sujet) in self.sujets.iter().enumerate() {
                if self.chantier_de(sujet).is_none()
                    && let Some(rangs) = chantiers.get_mut(&cle_du_rayon(&sujet.nom))
                {
                    rangs.push(rang);
                }
            }
        }
        let mut de_plusieurs: Vec<Option<Ligne>> = vec![None; self.sujets.len()];
        let mut pris = BTreeSet::new();
        for (cle, mut rangs) in chantiers {
            // L'étape qui a nommé le but peut être archivée : le nom ne change pas pour autant.
            let sujets = Vec::from_iter(rangs.iter().map(|rang| &self.sujets[*rang]));
            let nom = self.nom_du_chantier(&cle, sujets.into_iter());
            rangs.retain(|rang| !archive(rang));
            rangs.sort_unstable();
            let Some(dernier) = rangs.first() else {
                continue;
            };
            let tenu = |rang: &usize| self.rayons.tenu(&self.sujets[*rang]);
            // Une livraison qui ne nomme aucun dossier n'en sort pas tout le chantier.
            let chef = (rangs.iter().find(|rang| tenu(rang).is_some()))
                .or_else(|| rangs.iter().find(|rang| rayons[**rang].is_some()));
            let rayon = rayons[*chef.unwrap_or(dernier)];
            let ici = cle_du_rayon(rayon.unwrap_or_default());
            rangs.retain(|rang| tenu(rang).is_none_or(|nom| cle_du_rayon(nom) == ici));
            if rangs.len() < 2 {
                continue;
            }
            de_plusieurs[rangs[0]] = Some(Ligne {
                rayon,
                chantier: nom,
                sujets: rangs.iter().map(|rang| &self.sujets[*rang]).collect(),
            });
            pris.extend(rangs);
        }
        (de_plusieurs.into_iter().enumerate())
            .filter_map(|(rang, ligne)| match ligne {
                None if pris.contains(&rang) => None,
                None => Some(Ligne {
                    rayon: rayons[rang],
                    chantier: None,
                    sujets: vec![&self.sujets[rang]],
                }),
                ligne => ligne,
            })
            .collect()
    }

    /// La ligne où un sujet se montre.
    pub fn ligne_de(&self, sujet: &str) -> Option<Ligne<'_>> {
        (self.lignes().into_iter()).find(|ligne| ligne.contient(sujet))
    }
}

/// Ce qu'un geste change dans la liste.
impl Rayons {
    /// La personne pose un sujet sur un chantier : il y entre, et va dans son dossier.
    pub fn poser_sur_un_chantier(&mut self, sujet: &Sujet, sur: &Ligne) {
        self.regrouper(&[sujet], sur.nom(), Par::Personne);
        self.ranger(&[sujet], sur.rayon.unwrap_or_default(), Par::Personne);
    }

    /// La personne pose un sujet sur un dossier. S'il était dans un chantier, il en sort. Archivé, il garde
    /// le sien : il y reviendra avec une nouvelle livraison.
    pub fn poser_sur_un_dossier(&mut self, sujet: &Sujet, de: &Ligne, rayon: &str) {
        if de.chantier.is_some() && !est_les_archives(rayon) {
            self.regrouper(&[sujet], "", Par::Personne);
        }
        self.ranger(&[sujet], rayon, Par::Personne);
    }
}

/// Les mots d'un nom qui disent son but, au singulier et sans accents. Un numéro n'en dit rien : « Essai
/// 11 » va avec les autres essais.
pub fn mots(nom: &str) -> BTreeSet<String> {
    (cle_du_rayon(nom).split('-'))
        .filter(|mot| mot.len() > 2 && !MOTS_VIDES.contains(mot))
        .filter(|mot| !mot.bytes().all(|lettre| lettre.is_ascii_digit()))
        .map(String::from)
        .collect()
}

/// Le même mot, ou un mot de la même famille : « combat » et « combattre ».
pub fn meme_mot(un: &str, autre: &str) -> bool {
    let (court, long) = if un.len() < autre.len() {
        (un, autre)
    } else {
        (autre, un)
    };
    un == autre || court.len() > 4 && long.starts_with(court)
}

/// Deux noms de chantiers différents, qui disent sans doute le même but.
pub fn se_ressemblent(un: &str, autre: &str) -> bool {
    let (un, autre) = (mots(un), mots(autre));
    let communs = (un.iter())
        .filter(|mot| autre.iter().any(|autre| meme_mot(mot, autre)))
        .count();
    communs > 0 && (2 * communs) as f32 >= PRESQUE_PAREIL * (un.len() + autre.len()) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bibliotheque::{self, cle};
    use crate::rayons::FICHIER;
    use std::path::Path;

    /// Un dépôt, à cette heure du 24 décembre.
    fn livrer(racine: &Path, sujet: &str, heure: u32, dossier: &str, chantier: &str) {
        let depot = (racine.join(cle(sujet))).join(format!("2026-12-24-{heure:02}00-agent"));
        std::fs::create_dir_all(&depot).unwrap();
        let json = serde_json::json!({
            "sujet": sujet, "fil": "Agent", "dossier": dossier, "chantier": chantier,
            "date": format!("2026-12-24T{heure:02}:00:00Z"),
            "vues": [{ "vue": "page", "adresse": "https://exemple.fr" }],
        });
        std::fs::write(depot.join("depot.json"), json.to_string()).unwrap();
    }

    fn combats() -> tempfile::TempDir {
        let racine = tempfile::tempdir().unwrap();
        let ici = racine.path();
        livrer(ici, "Essai 1, le départ", 1, "Combat", "Le combat se sent");
        livrer(ici, "Essai 2, la foule", 4, "Combat", "le combat se sent");
        livrer(ici, "Essai 3, la pluie", 3, "Combat", "Le combats se sent");
        livrer(ici, "La boutique", 2, "Interfaces", "La boutique");
        racine
    }

    /// Chaque ligne : « dossier / chantier : sujets ».
    fn liste(racine: &Path) -> Vec<String> {
        let biblio = bibliotheque::lire(racine);
        (biblio.lignes().iter())
            .map(|ligne| {
                let sujets = Vec::from_iter(ligne.sujets.iter().map(|sujet| sujet.nom.as_str()));
                let (rayon, chantier) = (ligne.rayon.unwrap_or("-"), ligne.chantier.unwrap_or("-"));
                format!("{rayon} / {chantier} : {}", sujets.join(" + "))
            })
            .collect()
    }

    /// Change le classement comme le fait la souris.
    fn a_la_souris(racine: &Path, geste: impl FnOnce(&mut Rayons, &Bibliotheque)) {
        let biblio = bibliotheque::lire(racine);
        Rayons::changer(racine, |rayons| geste(rayons, &biblio)).unwrap();
    }

    #[test]
    fn un_chantier_tient_sur_une_ligne_le_plus_recent_devant() {
        let racine = combats();
        let ici = racine.path();
        assert_eq!(
            liste(ici),
            [
                "Combat / Le combat se sent : Essai 2, la foule + Essai 3, la pluie + Essai 1, le départ",
                "Interfaces / - : La boutique",
            ]
        );
        // Il se range dans le dossier de son sujet le plus récent.
        livrer(ici, "Le bilan", 5, "Documents", "Le combat se sent");
        assert!(liste(ici)[0].starts_with("Documents / Le combat se sent : Le bilan + Essai 2"));
        // Livré sans dossier, un sujet va où est son chantier.
        livrer(ici, "Le détail", 6, "", "Le combat se sent");
        assert!(liste(ici)[0].starts_with("Documents / Le combat se sent : Le détail + Le bilan"));
        std::fs::remove_dir_all(ici.join("le-detail")).unwrap();
        // Un sujet archivé en sort, sans quitter la liste. Seul, l'autre redevient une ligne ordinaire.
        for sujet in ["Le bilan", "Essai 2, la foule", "Essai 3, la pluie"] {
            livrer(ici, sujet, 6, "Archives", "");
        }
        assert_eq!(
            liste(ici),
            [
                "Archives / - : Essai 2, la foule",
                "Archives / - : Essai 3, la pluie",
                "Archives / - : Le bilan",
                "Interfaces / - : La boutique",
                "Combat / - : Essai 1, le départ",
            ]
        );
    }

    #[test]
    fn un_sujet_sans_chantier_reste_seul_jusqu_a_ce_qu_on_nomme_son_but() {
        let racine = tempfile::tempdir().unwrap();
        let ici = racine.path();
        livrer(ici, "Le port", 1, "Lieux", "");
        livrer(ici, "Les ports", 2, "Lieux", "");
        assert_eq!(liste(ici).len(), 2, "deux noms proches ne suffisent pas");
        // Une suite reprend le nom du premier : ils vont ensemble.
        livrer(ici, "Le port, la nuit", 3, "Lieux", "Le port");
        assert_eq!(
            liste(ici)[0],
            "Lieux / Le port : Le port, la nuit + Le port"
        );
    }

    #[test]
    fn une_liste_filtree_ne_garde_du_chantier_que_ce_qui_passe() {
        let racine = combats();
        let biblio = bibliotheque::lire(racine.path());
        let mut lignes = biblio.lignes();
        garder(&mut lignes, |sujet| sujet.nom != "Essai 2, la foule");
        assert_eq!(lignes[0].chantier, Some("Le combat se sent"));
        assert_eq!(lignes[0].premier().nom, "Essai 3, la pluie");
        garder(&mut lignes, |sujet| sujet.nom.starts_with("Essai 1"));
        assert_eq!((lignes.len(), lignes[0].chantier), (1, None));
        assert_eq!(lignes[0].nom(), "Essai 1, le départ");
    }

    /// Les noms que « Now » montre à ce moment-là. `attend` : les sujets pas encore ouverts.
    fn en_haut(racine: &Path, quand: &str, attend: &[&str]) -> Vec<String> {
        let biblio = bibliotheque::lire(racine);
        let quand = quand.parse().unwrap();
        let attend = |sujet: &Sujet| attend.contains(&sujet.nom.as_str());
        let lignes = recentes(biblio.lignes(), quand, attend);
        lignes.iter().map(|ligne| ligne.nom().to_string()).collect()
    }

    #[test]
    fn tout_ouvert_now_montre_cinq_lignes_au_plus_et_un_chantier_une_seule_fois() {
        let racine = combats();
        let ici = racine.path();
        for (rang, sujet) in ["Un", "Deux", "Trois", "Quatre", "Cinq"].iter().enumerate() {
            livrer(ici, sujet, 10 + rang as u32, "Lieux", sujet);
        }
        livrer(ici, "Un vieux plan", 20, "Archives", "");
        assert_eq!(
            en_haut(ici, "2026-12-25T00:00:00Z", &[]),
            ["Cinq", "Quatre", "Trois", "Deux", "Un"]
        );
        // Trois jours après, au plus : le chantier compte une fois, à l'âge de son dernier sujet.
        assert_eq!(en_haut(ici, "2026-12-27T13:30:00Z", &[]), ["Cinq"]);
        assert!(en_haut(ici, "2026-12-27T14:30:00Z", &[]).is_empty());
        let combats = combats();
        assert_eq!(
            en_haut(combats.path(), "2026-12-27T03:30:00Z", &[]),
            ["Le combat se sent"]
        );
    }

    #[test]
    fn ce_qui_attend_est_toujours_en_haut_quels_que_soient_son_age_et_son_rang() {
        let racine = combats();
        let ici = racine.path();
        let plans = ["Un", "Deux", "Trois", "Quatre", "Cinq", "Six"];
        for (rang, sujet) in plans.iter().enumerate() {
            livrer(ici, sujet, 10 + rang as u32, "Lieux", sujet);
        }
        livrer(ici, "Un vieux plan", 20, "Archives", "");
        let (le_soir, dix_jours_apres) = ("2026-12-25T00:00:00Z", "2027-01-03T20:00:00Z");
        // Six sujets seuls : les six y sont, et plus aucune place ne reste pour ce qui est déjà ouvert.
        assert_eq!(
            en_haut(ici, le_soir, &plans),
            ["Six", "Cinq", "Quatre", "Trois", "Deux", "Un"]
        );
        // Un seul attend, derrière tous les autres : il prend une place, le reste se partage les quatre.
        assert_eq!(
            en_haut(ici, le_soir, &["La boutique"]),
            ["Six", "Cinq", "Quatre", "Trois", "La boutique"]
        );
        // Dix jours plus tard, il y est encore. Une étape d'avant y garde son chantier. Archivé, jamais.
        let attend = ["La boutique", "Essai 1, le départ", "Un vieux plan"];
        assert_eq!(
            en_haut(ici, dix_jours_apres, &attend),
            ["Le combat se sent", "La boutique"]
        );
    }

    #[test]
    fn sous_un_chantier_chaque_sujet_qui_attend_a_sa_ligne() {
        let racine = tempfile::tempdir().unwrap();
        let sujets = ["Un", "Deux", "Trois", "Quatre", "Cinq", "Six"];
        for (rang, sujet) in sujets.iter().enumerate() {
            livrer(
                racine.path(),
                sujet,
                rang as u32,
                "Lieux",
                "Le tour du port",
            );
        }
        let biblio = bibliotheque::lire(racine.path());
        let lignes = biblio.lignes();
        let attente = |attend: &[&str]| {
            let (montres, replies) =
                en_attente(&lignes[0], |sujet| attend.contains(&sujet.nom.as_str()));
            let noms = |sujets: Vec<&Sujet>| -> Vec<String> {
                sujets.iter().map(|sujet| sujet.nom.clone()).collect()
            };
            (noms(montres), noms(replies))
        };
        let rien: Vec<String> = Vec::new();
        // Rien n'attend, ou seulement le dernier livré : la ligne du chantier suffit.
        assert_eq!(attente(&[]), (rien.clone(), rien.clone()));
        assert_eq!(attente(&["Six"]), (rien.clone(), rien.clone()));
        // Une étape d'avant, même seule, a sa ligne.
        assert_eq!(attente(&["Deux"]), (vec!["Deux".into()], rien.clone()));
        let (montres, replies) = attente(&["Trois", "Quatre", "Cinq", "Six"]);
        assert_eq!(montres, ["Six", "Cinq", "Quatre", "Trois"]);
        assert_eq!(replies, rien);
        // Au-delà de quatre, trois et le reste.
        let (montres, replies) = attente(&sujets);
        assert_eq!(montres, ["Six", "Cinq", "Quatre"]);
        assert_eq!(replies, ["Trois", "Deux", "Un"]);
    }

    #[test]
    fn sous_son_chantier_un_sujet_n_en_redit_pas_le_nom() {
        for (sujet, court) in [
            ("Le combat se sent : la pluie", "La pluie"),
            ("le COMBAT se sent, l'hiver", "L'hiver"),
            ("Le combat se sent - 2e essai", "2e essai"),
            ("Le combat se sent \u{2014} au port", "Au port"),
            ("Le combats se sent\u{2013}la nuit", "La nuit"),
            ("Le combat se sent · « la fin »", "« La fin »"),
            // Un accent en première lettre, d'un seul signe ou de deux.
            ("Le combat se sent : été", "Été"),
            ("Le combat se sent : e\u{301}te\u{301}", "E\u{301}te\u{301}"),
            ("Le combat se sent : œuvre", "Œuvre"),
            // Rien à enlever : pas de séparation, pas de suite, un mot composé, un autre début.
            ("Le combat se sent", "Le combat se sent"),
            ("Le combat se sent mieux", "Le combat se sent mieux"),
            ("Le combat se sent :", "Le combat se sent :"),
            ("Le combat se sent-il", "Le combat se sent-il"),
            ("Le combat : la pluie", "Le combat : la pluie"),
            ("La pluie", "La pluie"),
        ] {
            assert_eq!(nom_court(sujet, "Le combat se sent"), court);
        }
        // Une séparation peut être dans le nom du chantier lui-même.
        assert_eq!(
            nom_court("Voir, puis agir : le port", "Voir, puis agir"),
            "Le port"
        );
        assert_eq!(nom_court("敵 : 夜", "敵"), "夜");
    }

    #[test]
    fn a_la_souris_un_sujet_entre_dans_un_chantier_et_en_sort() {
        let racine = combats();
        let ici = racine.path();
        a_la_souris(ici, |rayons, biblio| {
            let boutique = biblio.sujet("la-boutique").unwrap();
            let sur = biblio.ligne_de("essai-1-le-depart").unwrap();
            rayons.poser_sur_un_chantier(boutique, &sur);
        });
        assert_eq!(liste(ici).len(), 1);
        assert!(liste(ici)[0].contains("Essai 3, la pluie + La boutique + Essai 1"));
        // Ni son dossier ni son chantier ne bougent quand il est livré de nouveau.
        livrer(ici, "La boutique", 9, "Interfaces", "La boutique");
        assert!(liste(ici)[0].starts_with("Combat / Le combat se sent : La boutique + Essai 2"));
        // Posé sur le dossier, il en sort. Son dépôt ne l'y remet pas.
        a_la_souris(ici, |rayons, biblio| {
            let essai = biblio.sujet("essai-3-la-pluie").unwrap();
            let de = biblio.ligne_de("essai-3-la-pluie").unwrap();
            rayons.poser_sur_un_dossier(essai, &de, "Combat");
        });
        livrer(ici, "Essai 3, la pluie", 10, "Sons", "Le combat se sent");
        assert_eq!(liste(ici)[0], "Combat / - : Essai 3, la pluie");
        assert_eq!(liste(ici).len(), 2);
    }

    #[test]
    fn un_chantier_deplace_emmene_tout_et_y_reste() {
        let racine = combats();
        let ici = racine.path();
        a_la_souris(ici, |rayons, biblio| {
            let ligne = biblio.ligne_de("essai-1-le-depart").unwrap();
            rayons.ranger(&ligne.sujets, "À revoir", Par::Personne);
        });
        assert!(liste(ici)[0].starts_with("À revoir / Le combat se sent : Essai 2"));
        // Une étape de plus, livrée ailleurs, le rejoint sans l'emmener.
        livrer(ici, "Essai 4, la fin", 11, "Combat", "Le combat se sent");
        assert!(liste(ici)[0].starts_with("À revoir / Le combat se sent : Essai 4"));
        // Une livraison qui dit remplacer ce que la personne a placé ne l'archive pas.
        livrer(ici, "Le grand combat", 12, "Combat", "Le grand combat");
        let fichier = ici.join("le-grand-combat/2026-12-24-1200-agent/depot.json");
        let texte = std::fs::read_to_string(&fichier).unwrap();
        let mut json: serde_json::Value = serde_json::from_str(&texte).unwrap();
        json["remplace"] = "Essai 1, le départ".into();
        std::fs::write(&fichier, json.to_string()).unwrap();
        assert!(liste(ici)[1].ends_with("+ Essai 1, le départ"));
    }

    #[test]
    fn ce_que_la_personne_a_mis_dans_un_dossier_y_reste_meme_dans_un_chantier() {
        let racine = combats();
        let ici = racine.path();
        for (sujet, dossier) in [("essai-1-le-depart", "Un"), ("essai-3-la-pluie", "Deux")] {
            a_la_souris(ici, |rayons, biblio| {
                let sujet = biblio.sujet(sujet).unwrap();
                rayons.ranger(&[sujet], dossier, Par::Personne);
            });
        }
        assert_eq!(
            liste(ici),
            [
                "Deux / Le combat se sent : Essai 2, la foule + Essai 3, la pluie",
                "Interfaces / - : La boutique",
                "Un / - : Essai 1, le départ",
            ]
        );
    }

    #[test]
    fn un_chantier_renomme_garde_ses_sujets_et_son_nom() {
        let racine = combats();
        let ici = racine.path();
        livrer(ici, "Essai 1, le départ", 5, "Archives", "");
        a_la_souris(ici, |rayons, biblio| {
            let membres = biblio.membres("LE COMBAT SE SENT");
            assert_eq!(membres.len(), 3, "l'archivé en est encore");
            rayons.regrouper(&membres, "Les moissons", Par::Personne);
        });
        // Ressorti des archives, il revient sous le nouveau nom, et une autre écriture ne le change pas.
        livrer(ici, "Essai 1, le départ", 7, "Combat", "Le combat se sent");
        livrer(ici, "Essai 5, l'air", 8, "Combat", "LES MOISSON");
        assert!(liste(ici)[0].starts_with("Combat / Les moissons : Essai 5, l'air + Essai 1"));
        assert_eq!(liste(ici).len(), 2);
    }

    #[test]
    fn un_classement_de_la_1_3_2_se_relit_sans_rien_perdre() {
        let racine = combats();
        let ici = racine.path();
        let avant = r#"{
          "dossiers": [
            { "nom": "Lieux", "sujets": ["la-boutique"] },
            { "nom": "Archives", "sujets": ["essai-1-le-depart"] },
            { "nom": "", "sujets": ["essai-3-la-pluie"] },
            { "nom": "Idées", "sujets": [] }
          ],
          "archives": { "essai-1-le-depart": "2026-12-24-0100-agent" },
          "ranges": { "la-boutique": "2026-12-25T10:00:00Z", "essai-3-la-pluie": "2026-12-25T11:00:00Z" }
        }"#;
        std::fs::write(ici.join(FICHIER), avant).unwrap();
        let biblio = bibliotheque::lire(ici);
        assert_eq!(biblio.problemes, Vec::<String>::new());
        assert_eq!(biblio.rayon_de(&biblio.sujets[3]), Some("Archives"));
        // Rien n'y dit qui a rangé : un agent peut donc encore y toucher.
        assert!((biblio.sujets.iter()).all(|sujet| biblio.rayons.tenu(sujet).is_none()));
        let json = |texte: &str| serde_json::from_str::<serde_json::Value>(texte).unwrap();
        let relu = serde_json::to_value(&biblio.rayons).unwrap();
        assert_eq!(relu, json(avant));
        // Un chantier s'y ajoute, et tout le reste demeure.
        a_la_souris(ici, |rayons, biblio| {
            let boutique = biblio.sujet("la-boutique").unwrap();
            rayons.regrouper(&[boutique], "Acheter", Par::Agent);
        });
        let mut apres = json(&std::fs::read_to_string(ici.join(FICHIER)).unwrap());
        let ajoute = apres.as_object_mut().unwrap().remove("chantiers").unwrap();
        assert_eq!(ajoute[0]["nom"], "Acheter");
        assert_eq!(apres, json(avant));
    }

    #[test]
    fn deux_noms_se_ressemblent_par_leurs_mots() {
        assert_eq!(
            mots("Les 3 essais, pour le Combat"),
            ["combat", "essai"].map(String::from).into()
        );
        for (un, autre) in [
            ("Les moissons de combat", "Moisson du combat"),
            ("A fair fight", "The fair fighting"),
            ("Le menu du port, le soir", "Le menu du port"),
        ] {
            assert!(se_ressemblent(un, autre), "{un} / {autre}");
        }
        for (un, autre) in [
            ("Les moissons de combat", "Combat"),
            ("Les combats du port", "Les combats du phare"),
            ("Les lampes", "Les lames"),
            ("1", "2"),
        ] {
            assert!(!se_ressemblent(un, autre), "{un} / {autre}");
        }
        assert_eq!(nom_de_chantier(" Le  port "), Ok("Le port".to_string()));
        for refuse in ["", "none", "Archives", &"a".repeat(41)] {
            assert!(nom_de_chantier(refuse).is_err(), "{refuse}");
        }
    }
}
