//! La liste, essayée comme une personne s'en sert : la fenêtre se dessine en mémoire, sans écran ni carte
//! graphique, et reçoit de vrais clics et de vrais gestes (`ui::testkit`).

use super::Fenetre;
use crate::Demandes;
use crate::bibliotheque::{self, cle};
use crate::commandes::{ARanger, Commande, faire};
use crate::reglages::{self, Reglages};
use gpui_kit::{AppContext as _, TestAppContext};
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

/// La fenêtre de Calque, telle qu'elle s'ouvre sur ces livrables. Rien n'y a encore été vu.
fn ouvrir(cx: &TestAppContext, racine: &Path, sujet: Option<&str>) -> Harness<Fenetre> {
    ouvrir_haute(cx, racine, sujet, 920.)
}

fn ouvrir_haute(
    cx: &TestAppContext,
    racine: &Path,
    sujet: Option<&str>,
    hauteur: f32,
) -> Harness<Fenetre> {
    cx.update(|cx| {
        let reglages = Reglages {
            vus_depuis: Some(Timestamp::UNIX_EPOCH),
            ..Reglages::default()
        };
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

/// Les lignes de la liste, de haut en bas.
fn lignes(ui: &mut Harness<Fenetre>) -> Vec<String> {
    let arbre = ui.frame();
    let mut lignes: Vec<_> = (arbre.nodes.iter())
        .filter(|noeud| {
            ["maintenant", "dossier", "chantier", "etapes", "sujet"]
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

#[gpui_kit::test]
fn a_l_ouverture_now_est_en_haut_et_tout_est_ferme(cx: &mut TestAppContext) {
    let racine = livrables();
    let mut ui = ouvrir(cx, racine.path(), None);
    assert_eq!(
        lignes(&mut ui),
        [
            "maintenant.essai-3",
            "maintenant.le-menu",
            "dossier.combat",
            "dossier.interface",
            "dossier.archive",
        ]
    );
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
    assert_eq!(ui.find("liste.dossier.combat").label, "Combat, 4 new");
    ui.frame().assert_no_conflicts();
    // Un clic en haut ouvre le sujet à regarder, et ne déplie rien en dessous.
    cliquer(&mut ui, "liste.maintenant.essai-3");
    assert_eq!(
        ui.read(|calque, _| calque.ouvert.clone()).as_deref(),
        Some("essai-3")
    );
    assert_eq!(lignes(&mut ui).len(), 5);
}

#[gpui_kit::test]
fn un_chantier_s_ouvre_sur_le_dernier_sujet_puis_sur_les_etapes(cx: &mut TestAppContext) {
    let racine = livrables();
    let mut ui = ouvrir(cx, racine.path(), None);
    cliquer(&mut ui, "liste.dossier.combat");
    assert_eq!(
        lignes(&mut ui)[2..5],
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
        lignes(&mut ui)[3..7],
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
        lignes(&mut ui)[4..8],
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
    assert_eq!(lignes(&mut ui).len(), 5);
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
    let en_haut = [
        sur(13.5, "maintenant.essai-3"),
        sur(13.5, "maintenant.le-menu"),
    ];
    assert_eq!(ronds(&mut ui), en_haut);
    // Fermé, le chantier porte le rond de ses sujets ; ouvert, chacun a le sien, sur son propre trait.
    cliquer(&mut ui, "liste.dossier.combat");
    let (dehors, dedans) = (44., 68.);
    assert_eq!(
        ronds(&mut ui)[2..],
        [
            sur(dehors, "chantier.un-combat-lisible"),
            sur(dehors, "sujet.la-forge")
        ]
    );
    cliquer(&mut ui, "liste.chantier.un-combat-lisible");
    assert_eq!(
        ronds(&mut ui)[2..],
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
