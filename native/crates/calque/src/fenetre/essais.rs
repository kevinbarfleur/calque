//! La liste, essayée comme une personne s'en sert : la fenêtre se dessine en mémoire, sans écran ni carte
//! graphique, et reçoit de vrais clics et de vrais gestes (`ui::testkit`).

use super::Fenetre;
use crate::Demandes;
use crate::bibliotheque::{self, cle};
use crate::commandes::{ARanger, Commande, faire};
use crate::reglages::{self, Reglages};
use gpui_kit::{AppContext as _, TestAppContext, point, px};
use jiff::{SignedDuration, Timestamp};
use std::path::Path;
use ui::testkit::{Harness, Options, same_color};
use ui::{ActiveTheme as _, Status};

/// Un livrable arrivé il y a tant d'heures.
fn livrer(racine: &Path, sujet: &str, heures: i64, dossier: &str, chantier: &str) {
    let date = Timestamp::now() - SignedDuration::from_hours(heures);
    let depot = racine
        .join(cle(sujet))
        .join(format!("{}-agent", crate::temps::pour_un_depot(date)));
    std::fs::create_dir_all(&depot).unwrap();
    let json = serde_json::json!({
        "sujet": sujet, "fil": "Agent", "dossier": dossier, "chantier": chantier, "titre": sujet,
        "date": date.to_string(), "a_regarder": ["Est-ce mieux ?"],
        "vues": [{ "vue": "fiche", "texte": "Ici." }],
    });
    std::fs::write(depot.join("depot.json"), json.to_string()).unwrap();
}

fn livrables() -> tempfile::TempDir {
    let racine = tempfile::tempdir().unwrap();
    let ici = racine.path();
    for (sujet, heures, dossier, chantier) in [
        ("Essai 3", 3, "Combat", "Un combat lisible"),
        ("Le menu", 14, "Interfaces", ""),
        ("Essai 2", 30, "Combat", "Un combat lisible"),
        ("Essai 1", 100, "Combat", "Un combat lisible"),
        ("La forge", 120, "Combat", "La forge"),
        ("Un brouillon", 1, "Archives", ""),
    ] {
        livrer(ici, sujet, heures, dossier, chantier);
    }
    racine
}

/// La fenêtre de Calque, telle qu'elle s'ouvre sur ces livrables. Rien n'y a encore été ouvert.
fn ouvrir(cx: &TestAppContext, racine: &Path, sujet: Option<&str>) -> Harness<Fenetre> {
    ouvrir_haute(cx, racine, sujet, 920.)
}

/// La même, quand la personne a déjà ouvert ces sujets.
fn rouvrir(cx: &TestAppContext, racine: &Path, ouverts: &[&str]) -> Harness<Fenetre> {
    monter(cx, racine, None, ouverts, 1200.)
}

fn ouvrir_haute(
    cx: &TestAppContext,
    racine: &Path,
    sujet: Option<&str>,
    hauteur: f32,
) -> Harness<Fenetre> {
    monter(cx, racine, sujet, &[], hauteur)
}

fn monter(
    cx: &TestAppContext,
    racine: &Path,
    sujet: Option<&str>,
    ouverts: &[&str],
    hauteur: f32,
) -> Harness<Fenetre> {
    let biblio = bibliotheque::lire(racine);
    cx.update(|cx| {
        let mut reglages = Reglages {
            vus_depuis: Some(Timestamp::UNIX_EPOCH),
            ..Reglages::default()
        };
        for cle in ouverts {
            reglages.marquer_vu(cle, &biblio.sujet(cle).unwrap().depots[0].cle);
        }
        reglages::d_essai(reglages, cx);
    });
    let demandes = Demandes {
        livrables: Some(racine.to_path_buf()),
        sujet: sujet.map(String::from),
        muet: true,
        ..Demandes::default()
    };
    let mut ui = Harness::mount(cx, Options::new(1520., hauteur), |window, cx| {
        cx.new(|cx| Fenetre::new(demandes, window, cx))
    });
    ui.wait_until("the list", |arbre| arbre.contains("liste.dossier.combat"));
    ui
}

/// Les sortes de lignes de « Now » : un chantier ou un sujet seul, ce qui attend dessous, et « N more ».
const EN_HAUT: &[&str] = &["maintenant", "attente", "suite"];

/// Les lignes de « Now », puis celles d'en dessous.
fn en_deux(ui: &mut Harness<Fenetre>) -> (Vec<String>, Vec<String>) {
    (lignes(ui).into_iter()).partition(|ligne| {
        let sorte = ligne.split('.').next().unwrap();
        EN_HAUT.contains(&sorte)
    })
}

fn en_haut(ui: &mut Harness<Fenetre>) -> Vec<String> {
    en_deux(ui).0
}

fn en_dessous(ui: &mut Harness<Fenetre>) -> Vec<String> {
    en_deux(ui).1
}

/// Les lignes de la liste, de haut en bas.
fn lignes(ui: &mut Harness<Fenetre>) -> Vec<String> {
    let arbre = ui.frame();
    let mut lignes: Vec<_> = (arbre.nodes.iter())
        .filter(|noeud| {
            [EN_HAUT, &["dossier", "chantier", "etapes", "sujet"]]
                .concat()
                .iter()
                .any(|sorte| noeud.id.starts_with(&format!("liste.{sorte}.")))
                && !noeud.id.ends_with(".menu")
                && !noeud.id.ends_with(".actions")
        })
        .map(|noeud| {
            (
                noeud.bounds.y,
                noeud.id.trim_start_matches("liste.").to_string(),
            )
        })
        .collect();
    lignes.sort_by(|a, b| a.0.total_cmp(&b.0));
    lignes.into_iter().map(|(_, id)| id).collect()
}

/// Laisse finir un pli, qui s'ouvre en douceur.
fn cliquer(ui: &mut Harness<Fenetre>, id: &str) {
    ui.click(id);
    for _ in 0..40 {
        ui.advance(std::time::Duration::from_millis(25));
        ui.frame();
    }
}

fn ligne_de(racine: &Path, sujet: &str) -> (Option<String>, Option<String>, usize) {
    let biblio = bibliotheque::lire(racine);
    let ligne = biblio.ligne_de(sujet).unwrap();
    let texte = |nom: Option<&str>| nom.map(String::from);
    (
        texte(ligne.rayon),
        texte(ligne.chantier),
        ligne.sujets.len(),
    )
}

/// Tout ce que `livrables` contient.
const TOUS: [&str; 6] = [
    "essai-1",
    "essai-2",
    "essai-3",
    "la-forge",
    "le-menu",
    "un-brouillon",
];

#[gpui_kit::test]
fn tout_ouvert_la_liste_est_celle_de_la_1_4_0(cx: &mut TestAppContext) {
    let racine = livrables();
    let mut ui = rouvrir(cx, racine.path(), &TOUS);
    let attendues = [
        "maintenant.essai-3",
        "maintenant.le-menu",
        "dossier.combat",
        "dossier.interface",
        "dossier.archive",
    ];
    assert_eq!(lignes(&mut ui), attendues);
    let chantier = ui.find("liste.maintenant.essai-3");
    let dit = "Un combat lisible, Essai 3 · 1 question for you";
    assert_eq!(chantier.label, dit);
    let menu = ui.find("liste.maintenant.le-menu");
    assert_eq!(menu.label, "Le menu, Interfaces · 1 question for you");
    // Deux lignes de texte chacune, comme sur le dessin.
    assert_eq!(
        (chantier.bounds.height, menu.bounds.y - chantier.bounds.y),
        (44., 48.)
    );
    assert_eq!(ui.find("liste.dossier.combat").label, "Combat");
    assert!(ronds(&mut ui).is_empty());
    ui.frame().assert_no_conflicts();
    // Un clic en haut ouvre le sujet à regarder, et rien ne bouge en dessous.
    cliquer(&mut ui, "liste.maintenant.essai-3");
    assert_eq!(
        ui.read(|calque, _| calque.ouvert.clone()).as_deref(),
        Some("essai-3")
    );
    assert!(ui.find("liste.maintenant.essai-3").states.selected);
    assert_eq!(lignes(&mut ui), attendues);
}

#[gpui_kit::test]
fn now_montre_tout_ce_qui_n_a_jamais_ete_ouvert(cx: &mut TestAppContext) {
    let racine = livrables();
    livrer(racine.path(), "Essai 0", 240, "Combat", "Un combat lisible");
    // Quatre sujets d'un chantier : quatre lignes, même celle qui a dix jours. Et la forge, qui en a cinq.
    let mut ui = ouvrir(cx, racine.path(), None);
    assert_eq!(
        en_haut(&mut ui),
        [
            "maintenant.essai-3",
            "attente.essai-3",
            "attente.essai-2",
            "attente.essai-1",
            "attente.essai-0",
            "maintenant.le-menu",
            "maintenant.la-forge",
        ]
    );
    let chantier = ui.find("liste.maintenant.essai-3");
    assert_eq!(chantier.label, "Un combat lisible, 4 to open");
    let (premier, second) = (
        ui.find("liste.attente.essai-3"),
        ui.find("liste.attente.essai-2"),
    );
    assert_eq!(premier.label, "Essai 3, Un combat lisible");
    assert_eq!(premier.value.as_deref(), Some("3h"));
    // En retrait sous le chantier, qui garde ses deux rangs, et dans la colonne.
    assert_eq!(chantier.bounds.height, 44.);
    assert_eq!(premier.bounds.x - chantier.bounds.x, 24.);
    assert_eq!(second.bounds.y - premier.bounds.y, 29.);
    assert_eq!(
        premier.bounds.x + premier.bounds.width,
        chantier.bounds.x + chantier.bounds.width
    );
    ui.frame().assert_no_conflicts();
    // Il n'attend que le dernier livré : la ligne du chantier suffit, avec son rond.
    let ouverts = ["essai-0", "essai-1", "essai-2", "le-menu", "la-forge"];
    let mut ui = rouvrir(cx, racine.path(), &ouverts);
    assert_eq!(
        en_haut(&mut ui),
        ["maintenant.essai-3", "maintenant.le-menu"]
    );
    let chantier = ui.find("liste.maintenant.essai-3");
    assert_eq!(
        chantier.label,
        "Un combat lisible, Essai 3 · 1 question for you"
    );
    assert_eq!(
        ronds(&mut ui),
        [(13.5, "liste.maintenant.essai-3".to_string())]
    );
    // Le dernier est ouvert, pas les trois autres. La ligne du chantier y mène toujours.
    let mut ui = rouvrir(cx, racine.path(), &["essai-3", "le-menu", "la-forge"]);
    let trois = [
        "maintenant.essai-3",
        "attente.essai-2",
        "attente.essai-1",
        "attente.essai-0",
        "maintenant.le-menu",
    ];
    assert_eq!(en_haut(&mut ui), trois);
    let chantier = ui.find("liste.maintenant.essai-3");
    assert_eq!(chantier.label, "Un combat lisible, 3 to open");
    cliquer(&mut ui, "liste.maintenant.essai-3");
    assert_eq!(
        ui.read(|calque, _| calque.ouvert.clone()).as_deref(),
        Some("essai-3")
    );
    assert!(ui.find("liste.maintenant.essai-3").states.selected);
    assert_eq!(en_haut(&mut ui), trois);
}

#[gpui_kit::test]
fn au_dela_de_quatre_la_suite_se_deplie_sur_place(cx: &mut TestAppContext) {
    let racine = tempfile::tempdir().unwrap();
    for rang in 1..7 {
        let sujet = format!("Essai {rang}");
        livrer(racine.path(), &sujet, rang, "Combat", "Un combat lisible");
    }
    let mut ui = ouvrir(cx, racine.path(), None);
    let repliees = [
        "maintenant.essai-1",
        "attente.essai-1",
        "attente.essai-2",
        "attente.essai-3",
        "suite.un-combat-lisible",
    ];
    assert_eq!(en_haut(&mut ui), repliees);
    let suite = ui.find("liste.suite.un-combat-lisible");
    assert_eq!(
        (suite.label.as_ref(), suite.states.expanded),
        ("3 more", false)
    );
    assert!(ronds(&mut ui).contains(&(37.5, "liste.suite.un-combat-lisible".to_string())));
    cliquer(&mut ui, "liste.suite.un-combat-lisible");
    let depliees = [
        &repliees[..],
        &["attente.essai-4", "attente.essai-5", "attente.essai-6"],
    ]
    .concat();
    assert_eq!(en_haut(&mut ui), depliees);
    assert!(ui.find("liste.suite.un-combat-lisible").states.expanded);
    ui.frame().assert_no_conflicts();
    cliquer(&mut ui, "liste.suite.un-combat-lisible");
    assert_eq!(en_haut(&mut ui), repliees);
}

/// Chaque ligne de la liste, et sa hauteur dans la fenêtre.
fn hauteurs(ui: &mut Harness<Fenetre>) -> Vec<(String, f32)> {
    (lignes(ui).into_iter())
        .map(|ligne| {
            let y = ui.find(&format!("liste.{ligne}")).bounds.y;
            (ligne, y)
        })
        .collect()
}

#[gpui_kit::test]
fn rien_ne_bouge_au_moment_d_un_clic_et_ce_qu_on_quitte_s_en_va(cx: &mut TestAppContext) {
    let racine = livrables();
    let mut ui = monter(cx, racine.path(), None, &[], 1200.);
    cliquer(&mut ui, "liste.dossier.combat");
    let avant = hauteurs(&mut ui);
    let ouvert = |ui: &mut Harness<Fenetre>| ui.read(|calque, _| calque.ouvert.clone()).unwrap();
    // De ligne en ligne, sans sortir de la liste : chacune s'ouvre, perd son rond et garde sa place.
    for (id, sujet, reste) in [
        ("liste.attente.essai-3", "essai-3", "2 to open"),
        ("liste.attente.essai-2", "essai-2", "1 to open"),
        ("liste.maintenant.la-forge", "la-forge", "1 to open"),
        (
            "liste.attente.essai-1",
            "essai-1",
            "Essai 3 · 1 question for you",
        ),
        (
            "liste.dossier.interface",
            "essai-1",
            "Essai 3 · 1 question for you",
        ),
    ] {
        // Un clic d'un seul coup : la liste est comparée tout de suite après.
        ui.click(id);
        let apres = hauteurs(&mut ui);
        assert_eq!(apres[..avant.len() - 2], avant[..avant.len() - 2], "{id}");
        assert_eq!(ouvert(&mut ui), sujet);
        let chantier = ui.find("liste.maintenant.essai-3");
        assert_eq!(chantier.label, format!("Un combat lisible, {reste}"));
    }
    let rond = |ligne: &str| (13.5, format!("liste.{ligne}"));
    assert_eq!(ronds(&mut ui), [rond("maintenant.le-menu")]);
    // La souris sortie de la liste, il ne reste que ce qu'on regarde, et ce qui a moins de trois jours.
    ui.hover(point(px(900.), px(700.)));
    assert_eq!(
        en_haut(&mut ui),
        [
            "maintenant.essai-3",
            "attente.essai-1",
            "maintenant.le-menu"
        ]
    );
    assert!(ui.find("liste.attente.essai-1").states.selected);
    // On passe à autre chose : sa ligne s'en va à son tour.
    ui.update(|calque, _, cx| calque.ouvrir_sujet("le-menu", cx));
    assert_eq!(
        en_haut(&mut ui),
        ["maintenant.essai-3", "maintenant.le-menu"]
    );
    // Y revenir ne la ramène pas : elle n'attend plus.
    ui.update(|calque, _, cx| calque.ouvrir_sujet("essai-1", cx));
    assert_eq!(
        en_haut(&mut ui),
        ["maintenant.essai-3", "maintenant.le-menu"]
    );
}

#[gpui_kit::test]
fn sous_son_chantier_un_sujet_s_annonce_en_entier(cx: &mut TestAppContext) {
    let racine = tempfile::tempdir().unwrap();
    let ici = racine.path();
    livrer(ici, "La boutique : été", 2, "Combat", "La boutique");
    livrer(ici, "La boutique : la nuit", 3, "Combat", "La boutique");
    let mut ui = ouvrir(cx, ici, None);
    let attente = ui.find("liste.attente.la-boutique-ete");
    assert_eq!(attente.label, "La boutique : été, La boutique");
    cliquer(&mut ui, "liste.dossier.combat");
    cliquer(&mut ui, "liste.chantier.la-boutique");
    let sujet = ui.find("liste.sujet.la-boutique-ete");
    assert_eq!(sujet.label, "La boutique : été");
    // Sous la souris, les actions de la ligne se nomment d'après ce qui y est écrit.
    ui.hover("liste.sujet.la-boutique-ete");
    let actions = ui.find("liste.sujet.la-boutique-ete.actions");
    assert_eq!(actions.label, "Actions for Été");
    let menu = ui.find("liste.sujet.la-boutique-ete.menu");
    assert_eq!(menu.label, "Organise “La boutique : été”");
}

#[gpui_kit::test]
fn un_chantier_s_ouvre_sur_le_dernier_sujet_puis_sur_les_etapes(cx: &mut TestAppContext) {
    let racine = livrables();
    let mut ui = ouvrir(cx, racine.path(), None);
    cliquer(&mut ui, "liste.dossier.combat");
    assert_eq!(
        en_dessous(&mut ui)[..3],
        [
            "dossier.combat",
            "chantier.un-combat-lisible",
            "sujet.la-forge"
        ]
    );
    let chantier = ui.find("liste.chantier.un-combat-lisible");
    assert_eq!(chantier.label, "Un combat lisible, 3 subjects, 3 new");
    cliquer(&mut ui, "liste.chantier.un-combat-lisible");
    assert_eq!(
        en_dessous(&mut ui)[1..5],
        [
            "chantier.un-combat-lisible",
            "sujet.essai-3",
            "etapes.un-combat-lisible",
            "sujet.la-forge",
        ]
    );
    assert_eq!(
        ui.find("liste.etapes.un-combat-lisible").label,
        "2 earlier steps"
    );
    // Un cran plus loin que le chantier, dans la colonne.
    let (dehors, dedans) = (
        ui.find("liste.sujet.la-forge"),
        ui.find("liste.sujet.essai-3"),
    );
    assert_eq!(dedans.bounds.x - dehors.bounds.x, 24.);
    assert!(dedans.bounds.x + dedans.bounds.width <= 320.);
    cliquer(&mut ui, "liste.etapes.un-combat-lisible");
    assert_eq!(
        en_dessous(&mut ui)[2..6],
        [
            "sujet.essai-3",
            "etapes.un-combat-lisible",
            "sujet.essai-2",
            "sujet.essai-1",
        ]
    );
    ui.frame().assert_no_conflicts();
    // Un second clic referme tout.
    cliquer(&mut ui, "liste.dossier.combat");
    assert_eq!(en_dessous(&mut ui).len(), 3);
}

/// Les ronds bleus peints dans la colonne : leur milieu, à gauche, et la ligne où ils sont.
fn ronds(ui: &mut Harness<Fenetre>) -> Vec<(f32, String)> {
    let bleu = ui
        .cx()
        .update(|cx| cx.theme().colors.hue(Status::Progress).solid);
    let arbre = ui.frame();
    let peints = ui.paint();
    let mut ronds: Vec<(f32, String)> = (peints.iter())
        .filter(|peint| {
            peint.bounds.x < 320. && peint.bounds.width == 7. && peint.bounds.height == 7.
        })
        .filter(|peint| peint.fill.is_some_and(|fond| same_color(fond, bleu, 0.01)))
        .map(|peint| {
            let milieu = peint.bounds.center();
            let sur = (arbre.nodes.iter())
                .find(|noeud| {
                    let (haut, bas) = (noeud.bounds.y, noeud.bounds.y + noeud.bounds.height);
                    let ligne = [
                        "liste.maintenant.",
                        "liste.attente.",
                        "liste.suite.",
                        "liste.sujet.",
                        "liste.chantier.",
                        "liste.etapes.",
                    ];
                    ligne.iter().any(|debut| noeud.id.starts_with(debut))
                        && (haut..bas).contains(&milieu.y.as_f32())
                })
                .map_or_else(String::new, |noeud| noeud.id.to_string());
            (milieu.x.as_f32(), sur)
        })
        .collect();
    // Un même rond peut se peindre en plusieurs fois.
    ronds.dedup();
    ronds
}

#[gpui_kit::test]
fn le_rond_bleu_est_sur_le_trait_de_ce_qui_est_nouveau(cx: &mut TestAppContext) {
    let racine = livrables();
    let mut ui = ouvrir(cx, racine.path(), None);
    let sur = |x: f32, id: &str| (x, format!("liste.{id}"));
    // Sous un chantier, chaque ligne a le sien, et le chantier n'en a pas.
    let en_haut = [
        sur(37.5, "attente.essai-3"),
        sur(37.5, "attente.essai-2"),
        sur(37.5, "attente.essai-1"),
        sur(13.5, "maintenant.le-menu"),
        sur(13.5, "maintenant.la-forge"),
    ];
    assert_eq!(ronds(&mut ui), en_haut);
    // Fermé, le chantier porte le rond de ses sujets ; ouvert, chacun a le sien, sur son propre trait.
    cliquer(&mut ui, "liste.dossier.combat");
    let (dehors, dedans) = (44., 68.);
    assert_eq!(
        ronds(&mut ui)[en_haut.len()..],
        [
            sur(dehors, "chantier.un-combat-lisible"),
            sur(dehors, "sujet.la-forge")
        ]
    );
    cliquer(&mut ui, "liste.chantier.un-combat-lisible");
    assert_eq!(
        ronds(&mut ui)[en_haut.len()..],
        [
            sur(dedans, "sujet.essai-3"),
            sur(dedans, "etapes.un-combat-lisible"),
            sur(dehors, "sujet.la-forge"),
        ]
    );
}

#[gpui_kit::test]
fn ouvrir_depuis_l_accueil_deplie_jusqu_au_sujet(cx: &mut TestAppContext) {
    let racine = livrables();
    // Assez haute pour que le bas de l'accueil se voie.
    let mut ui = ouvrir_haute(cx, racine.path(), None, 2400.);
    cliquer(&mut ui, "accueil.livraison.essai-1");
    let etape = ui.find("liste.sujet.essai-1");
    assert!(etape.states.selected);
    // Demandé au lancement, pareil. Le dernier sujet se voit sans les étapes d'avant.
    let mut ui = ouvrir(cx, racine.path(), Some("essai-3"));
    assert!(ui.find("liste.sujet.essai-3").states.selected);
    assert!(!lignes(&mut ui).contains(&"sujet.essai-2".to_string()));
}

#[gpui_kit::test]
fn un_autre_onglet_ne_montre_du_chantier_que_ce_qui_passe(cx: &mut TestAppContext) {
    let racine = livrables();
    // Deux des trois essais posent une question, et la forge aussi.
    for sujet in ["essai-1", "essai-2", "la-forge"] {
        let depot = std::fs::read_dir(racine.path().join(sujet)).unwrap();
        let depot = depot.flatten().next().unwrap().path();
        let fichier = depot.join("depot.json");
        let texte = std::fs::read_to_string(&fichier).unwrap();
        let mut json: serde_json::Value = serde_json::from_str(&texte).unwrap();
        json["vues"] = serde_json::json!([{ "vue": "page", "fichier": "a.html" }]);
        std::fs::write(depot.join("a.html"), r#"<div class="trancher">"#).unwrap();
        std::fs::write(fichier, json.to_string()).unwrap();
    }
    let mut ui = ouvrir(cx, racine.path(), None);
    let arbre = ui.frame();
    let onglet = (arbre.nodes.iter()).find(|noeud| noeud.label == "To answer: 3");
    let onglet = onglet.expect("the tab").id.to_string();
    cliquer(&mut ui, &onglet);
    assert_eq!(
        lignes(&mut ui),
        [
            "dossier.combat",
            "chantier.un-combat-lisible",
            "sujet.essai-2",
            "sujet.essai-1",
            "sujet.la-forge",
        ]
    );
    let chantier = ui.find("liste.chantier.un-combat-lisible");
    assert_eq!(chantier.label, "Un combat lisible, 2 subjects, 2 new");
}

#[gpui_kit::test]
fn ce_qui_se_glisse_reste_ou_on_le_pose(cx: &mut TestAppContext) {
    let racine = livrables();
    let ici = racine.path();
    let mut ui = ouvrir(cx, ici, None);
    cliquer(&mut ui, "liste.dossier.combat");
    let combat = || Some("Combat".to_string());
    let lisible = || Some("Un combat lisible".to_string());
    // Sur le chantier, il y entre ; sur le dossier, il en sort.
    ui.drag("liste.sujet.la-forge", "liste.chantier.un-combat-lisible");
    assert_eq!(ligne_de(ici, "la-forge"), (combat(), lisible(), 4));
    let sortir = Commande::Ranger(ARanger {
        quoi: vec!["La forge".into()],
        chantier: Some("none".into()),
        ..ARanger::default()
    });
    assert!(
        faire(&sortir, ici)
            .unwrap_err()
            .contains("arranged this themselves")
    );
    cliquer(&mut ui, "liste.chantier.un-combat-lisible");
    cliquer(&mut ui, "liste.etapes.un-combat-lisible");
    ui.drag("liste.sujet.la-forge", "liste.dossier.combat");
    assert_eq!(ligne_de(ici, "la-forge"), (combat(), None, 1));
    // Un chantier emmène tous ses sujets.
    ui.drag(
        "liste.chantier.un-combat-lisible",
        "liste.dossier.interface",
    );
    let interfaces = Some("Interfaces".to_string());
    assert_eq!(ligne_de(ici, "essai-1"), (interfaces, lisible(), 3));
    // Une livraison ne le ramène pas.
    livrer(ici, "Essai 4", 0, "Combat", "Un combat lisible");
    assert_eq!(ligne_de(ici, "essai-4").2, 4);
    assert_eq!(ligne_de(ici, "essai-4").0.as_deref(), Some("Interfaces"));
}

#[gpui_kit::test]
fn un_chantier_se_renomme_par_son_menu(cx: &mut TestAppContext) {
    let racine = livrables();
    let ici = racine.path();
    let mut ui = ouvrir(cx, ici, None);
    cliquer(&mut ui, "liste.dossier.combat");
    cliquer(&mut ui, "liste.chantier.un-combat-lisible");
    ui.right_click("liste.chantier.un-combat-lisible");
    let arbre = ui.wait_until("the menu", |arbre| {
        arbre.nodes.iter().any(|noeud| noeud.label == "Rename")
    });
    let renommer = arbre.nodes.iter().find(|noeud| noeud.label == "Rename");
    let renommer = renommer.unwrap().id.to_string();
    cliquer(&mut ui, &renommer);
    ui.type_text("Se battre");
    ui.press("enter");
    ui.settle();
    let nouveau = Some("Se battre".to_string());
    assert_eq!(
        ligne_de(ici, "essai-1"),
        (Some("Combat".into()), nouveau, 3)
    );
    // Il était ouvert : il le reste sous son nouveau nom.
    assert!(lignes(&mut ui).contains(&"sujet.essai-3".to_string()));
}
