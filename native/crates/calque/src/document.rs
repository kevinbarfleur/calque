//! Le style commun des documents : la feuille, les gestes et les lettres que Calque prête aux pages qui
//! les demandent (`skill/document`).
//!
//! Une page les demande en nommant `calque/document.css`. Ce dossier `calque` voyage avec elle : elle
//! s'affiche donc pareil dans un navigateur, ou dans un Calque plus ancien. Avant de la montrer, Calque y
//! remet sa version. Corriger le style corrige ainsi, d'un coup, tous les documents faits avec lui.

use crate::bibliotheque::reste_dans_le_depot;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

/// Ce que Calque met dans le dossier `calque` d'une page. Les lettres voyagent avec leur licence.
pub const FICHIERS: [(&str, &[u8]); 6] = [
    (
        FEUILLE,
        include_bytes!("../../../../skill/document/document.css"),
    ),
    (
        "document.js",
        include_bytes!("../../../../skill/document/document.js"),
    ),
    (
        "Geist-Regular.woff2",
        include_bytes!("../../../../skill/document/Geist-Regular.woff2"),
    ),
    (
        "Geist-Medium.woff2",
        include_bytes!("../../../../skill/document/Geist-Medium.woff2"),
    ),
    (
        "Geist-SemiBold.woff2",
        include_bytes!("../../../../skill/document/Geist-SemiBold.woff2"),
    ),
    (
        "OFL.txt",
        include_bytes!("../../../../skill/document/OFL.txt"),
    ),
];
const FEUILLE: &str = "document.css";
const DOSSIER: &str = "calque";
/// Ce qu'écrit une page qui les demande.
const DEMANDE: &str = "calque/document.css";
/// Elle le fait dans son en-tête : le reste n'a pas besoin d'être lu.
const DEBUT: u64 = 1 << 20;

/// Le dossier où cette page cherche le style de Calque, si elle le demande. `page` est un chemin du
/// dépôt.
pub fn dossier(depot: &Path, page: &str) -> Option<PathBuf> {
    if !reste_dans_le_depot(page) {
        return None;
    }
    let mut lu = Vec::new();
    let fichier = File::open(depot.join(page)).ok()?;
    fichier.take(DEBUT).read_to_end(&mut lu).ok()?;
    let texte = String::from_utf8_lossy(&lu);
    let place = texte.match_indices(DEMANDE).find_map(|(ou, _)| {
        let avant = &texte[..ou];
        let debut = avant.trim_end_matches(['.', '/']);
        // Une adresse d'ailleurs, ou une phrase qui en parle, ne demande rien.
        debut
            .ends_with(['"', '\'', '='])
            .then(|| place(page, &avant[debut.len()..]))
            .flatten()
    })?;
    Some(depot.join(place))
}

/// Le dossier `calque` que cette page appelle par ce début de chemin, `../` par exemple. `None` s'il est
/// hors du dépôt.
fn place(page: &str, debut: &str) -> Option<PathBuf> {
    let page = page.replace('\\', "/");
    let mut dossiers: Vec<&str> = page.split('/').collect();
    dossiers.pop();
    for pas in debut.split_terminator('/') {
        match pas {
            "." => {}
            ".." => {
                dossiers.pop()?;
            }
            _ => return None,
        }
    }
    dossiers.push(DOSSIER);
    Some(dossiers.into_iter().collect())
}

/// Met le style de Calque à côté d'une page qui le demande. N'écrit que ce qui a changé.
pub fn poser(depot: &Path, page: &str) -> io::Result<()> {
    let Some(dossier) = dossier(depot, page) else {
        return Ok(());
    };
    let deja = std::fs::read(dossier.join(FEUILLE)).unwrap_or_default();
    // Cette page vient d'un Calque plus récent que celui-ci : elle a peut-être besoin de ses nouveautés.
    if numero(&deja) > numero(FICHIERS[0].1) {
        return Ok(());
    }
    std::fs::create_dir_all(&dossier)?;
    for (nom, contenu) in FICHIERS {
        let chemin = dossier.join(nom);
        if std::fs::read(&chemin).is_ok_and(|deja| deja == contenu) {
            continue;
        }
        // Remplacé, pas réécrit : deux dépôts peuvent se partager un même fichier sur le disque.
        let provisoire = dossier.join(format!("{nom}.tmp"));
        std::fs::write(&provisoire, contenu)?;
        std::fs::rename(provisoire, chemin)?;
    }
    Ok(())
}

/// Le numéro d'une feuille, écrit dans sa première ligne : « Le style des documents de Calque, numéro 1. »
fn numero(feuille: &[u8]) -> Option<u32> {
    let ligne = feuille.split(|octet| *octet == b'\n').next()?;
    let ligne = String::from_utf8_lossy(ligne);
    let (_, suite) = ligne.split_once("numéro ")?;
    suite
        .split(|lettre: char| !lettre.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un dépôt avec une seule page, qui contient ce texte.
    fn depot(page: &str, texte: &str) -> tempfile::TempDir {
        let depot = tempfile::tempdir().unwrap();
        let page = depot.path().join(page);
        std::fs::create_dir_all(page.parent().unwrap()).unwrap();
        std::fs::write(page, texte).unwrap();
        depot
    }

    fn cherche(page: &str, texte: &str) -> Option<String> {
        let depot = depot(page, texte);
        let dossier = dossier(depot.path(), page)?;
        let dossier = dossier.strip_prefix(depot.path()).unwrap();
        Some(dossier.display().to_string().replace('\\', "/"))
    }

    #[test]
    fn une_page_dit_ou_elle_cherche_le_style() {
        let lien = |chemin: &str| format!("<link rel=\"stylesheet\" href=\"{chemin}\">");
        let page = |chemin: &str| cherche("bilan/page.html", &lien(chemin));
        assert_eq!(page("calque/document.css").as_deref(), Some("bilan/calque"));
        assert_eq!(
            page("./calque/document.css").as_deref(),
            Some("bilan/calque")
        );
        assert_eq!(page("../calque/document.css").as_deref(), Some("calque"));
        assert_eq!(page("../../calque/document.css"), None, "hors du dépôt");
        assert_eq!(page("/calque/document.css"), None);
        assert_eq!(page("https://exemple.fr/calque/document.css"), None);
        assert_eq!(
            cherche("page.html", "<p>Sans style, ou calque/document.css.</p>"),
            None
        );
        let apostrophes = "<!-- calque/document.css --><link href='calque/document.css'>";
        assert_eq!(cherche("page.html", apostrophes).as_deref(), Some("calque"));
        assert_eq!(dossier(Path::new("/nulle/part"), "page.html"), None);
        assert_eq!(dossier(Path::new("/nulle/part"), "../page.html"), None);
    }

    #[test]
    fn calque_remet_sa_version_du_style() {
        let depot = depot("page.html", r#"<link href="calque/document.css">"#);
        let ici = depot.path().join("calque");
        poser(depot.path(), "page.html").unwrap();
        for (nom, contenu) in FICHIERS {
            assert_eq!(std::fs::read(ici.join(nom)).unwrap(), contenu, "{nom}");
        }
        let combien = || std::fs::read_dir(&ici).unwrap().count();
        assert_eq!(combien(), FICHIERS.len(), "rien de provisoire ne reste");
        // Une feuille changée à la main, ou d'un ancien Calque, est remplacée. L'autre dépôt qui se
        // partageait ce fichier garde le sien.
        let feuille = ici.join(FEUILLE);
        std::fs::write(&feuille, "/* Le style, numéro 0. */").unwrap();
        let partagee = depot.path().join("partagee.css");
        std::fs::hard_link(&feuille, &partagee).unwrap();
        poser(depot.path(), "page.html").unwrap();
        assert_eq!(std::fs::read(&feuille).unwrap(), FICHIERS[0].1);
        assert_eq!(
            std::fs::read(&partagee).unwrap(),
            "/* Le style, numéro 0. */".as_bytes()
        );
        // Celle d'un Calque plus récent reste.
        let recente = "/* Le style, numéro 9999. */\nbody { color: red }";
        std::fs::write(&feuille, recente).unwrap();
        poser(depot.path(), "page.html").unwrap();
        assert_eq!(std::fs::read(&feuille).unwrap(), recente.as_bytes());
        // Une page qui ne demande rien ne reçoit rien.
        let libre = self::depot("page.html", "<p>Une scène du jeu.</p>");
        poser(libre.path(), "page.html").unwrap();
        assert!(!libre.path().join("calque").exists());
    }

    /// Une page faite avec un style plus récent que celui de Calque garde le sien : c'est ce numéro qui le
    /// dit. Quand cet essai rate, un fichier du style a changé : augmenter le numéro de `document.css`,
    /// puis recopier ici ce que l'essai a trouvé.
    #[test]
    fn le_numero_change_avec_le_style() {
        let mut empreinte = 0xcbf2_9ce4_8422_2325_u64;
        for octet in FICHIERS.iter().flat_map(|(_, contenu)| *contenu) {
            empreinte = (empreinte ^ u64::from(*octet)).wrapping_mul(0x100_0000_01b3);
        }
        let trouve = format!(
            "numéro {}, {empreinte:016x}",
            numero(FICHIERS[0].1).unwrap()
        );
        assert_eq!(trouve, "numéro 2, 109a5ee37071e560");
    }

    #[test]
    fn le_style_a_un_numero() {
        assert!(numero(FICHIERS[0].1) >= Some(1));
        assert_eq!(numero("/* Le style, numéro 12. */\n".as_bytes()), Some(12));
        assert_eq!(numero(b"body {}"), None);
        assert_eq!(numero(b""), None);
    }
}
