//! The client against the answers recorded on the real service, replayed by
//! the fake: every route the application reads decodes into the contract
//! types, and every failure maps to its typed error.

use fake_service::{FakeService, Recordings};
use service::model::{ActivityKind, Place, PlaceKind, Source};
use service::{Client, Config, ServiceError};

const SCENE: &str = "v06_moulin_pastorale";
const LATEST: &str = "20261217-031606-946";

async fn fake() -> (FakeService, Client) {
    let fake = FakeService::start(Recordings::built_in().unwrap(), 0)
        .await
        .unwrap();
    let client = Client::new(fake.url(), &Config::default()).unwrap();
    (fake, client)
}

#[tokio::test]
async fn the_vignettes_name_their_source_and_latest_run() {
    let (_fake, client) = fake().await;
    let vignettes = client.vignettes().await.unwrap();
    let names: Vec<&str> = vignettes
        .iter()
        .map(|vignette| vignette.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "v01_tour_de_guet",
            "v02_moutier_lumiere",
            "v03_verreries_braises",
            "v04_vires_vertige",
            "v05_hautecombe_heroique",
            SCENE
        ]
    );
    let scenes: Vec<&str> = vignettes
        .iter()
        .filter(|vignette| vignette.is_scene())
        .map(|vignette| vignette.name.as_str())
        .collect();
    assert_eq!(scenes, [SCENE]);
    assert!(
        vignettes[..5]
            .iter()
            .all(|vignette| vignette.source == Source::Recipe)
    );

    let v06 = &vignettes[5];
    assert!(v06.short_title().starts_with("V06"));
    assert!(!v06.short_title().contains(':'));
    assert!(!v06.personality.is_empty());
    assert_eq!(v06.runs.len(), 13);
    let latest = v06.latest.as_ref().unwrap();
    assert_eq!(latest.run, LATEST);
    assert_eq!(latest.run, v06.runs[0]);
    assert_eq!(latest.images.len(), 8);
    assert_eq!(latest.ok, Some(true));
    assert_eq!(latest.t.as_deref(), Some("2026-12-17T03:16:17"));
}

#[tokio::test]
async fn a_run_gives_its_lights_views_and_images() {
    let (_fake, client) = fake().await;
    let runs = client.runs(SCENE).await.unwrap();
    assert_eq!(runs.len(), 13);
    assert_eq!(runs[0].run, LATEST);
    // A run from before `run.json` has its name and images only.
    let oldest = runs.last().unwrap();
    assert_eq!(oldest.t, None);
    assert_eq!(oldest.images.len(), 8);

    let detail = client.run(SCENE, LATEST).await.unwrap();
    assert_eq!(detail.name, SCENE);
    assert_eq!(detail.lights, ["fin-d-apres-midi", "matin-de-brume"]);
    assert_eq!(detail.views, ["arrivee", "la-ferme", "du-moulin", "champs"]);
    assert_eq!(detail.images.len(), 8);
    assert_eq!(
        detail.image("matin-de-brume", "arrivee"),
        Some("matin-de-brume__arrivee.png")
    );
    assert_eq!(detail.image("minuit", "arrivee"), None);
    assert!(detail.verdicts.is_empty());

    let old = client.run(SCENE, "20261216-205140").await.unwrap();
    assert_eq!(old.t, None);
    assert_eq!(old.views[0], "arrivee");

    let recipe = client
        .run("v01_tour_de_guet", "20261216-202134")
        .await
        .unwrap();
    assert!(!recipe.lights.is_empty() && !recipe.views.is_empty());
}

#[tokio::test]
async fn only_a_data_scene_has_an_outliner_and_changes() {
    let (_fake, client) = fake().await;
    assert_eq!(client.scene("v01_tour_de_guet").await.unwrap(), None);

    let outliner = client.scene(SCENE).await.unwrap().unwrap();
    assert_eq!(outliner.name, SCENE);
    assert_eq!(outliner.rev, "rev_7873a68a9ba5");
    assert_eq!(outliner.entities.len(), 22);
    let mill = outliner
        .entities
        .iter()
        .find(|entity| entity.id == "moulin")
        .unwrap();
    assert_eq!(mill.kind, "moulin");
    let smoke = outliner
        .entities
        .iter()
        .find(|entity| entity.id == "fumee-du-logis")
        .unwrap();
    assert_eq!(smoke.last.as_ref().unwrap().actor, "Main");

    let changes = client.history(SCENE).await.unwrap();
    let ids: Vec<&str> = changes.iter().map(|change| change.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "c1", "c2", "c3", "c4", "c5", "c6", "c7", "c8", "c9", "c10", "c11"
        ]
    );
    assert_eq!(changes[0].ops.len(), 3);
    assert_eq!(changes[10].rev, outliner.rev);
}

#[tokio::test]
async fn the_feed_reads_from_after() {
    let (_fake, client) = fake().await;
    let feed = client.activity(0).await.unwrap();
    assert_eq!(feed.len(), 40);
    for (index, entry) in feed.iter().enumerate() {
        assert_eq!(entry.n, index as u64);
    }
    let kinds: Vec<ActivityKind> = feed.iter().map(|entry| entry.kind()).collect();
    for kind in [
        ActivityKind::Change,
        ActivityKind::Render,
        ActivityKind::RenderStart,
        ActivityKind::Style,
    ] {
        assert!(kinds.contains(&kind), "{kind:?}");
    }
    let change = feed
        .iter()
        .find(|entry| entry.kind() == ActivityKind::Change)
        .unwrap();
    assert!(change.ops.is_some() && change.label.is_some());
    let render = feed
        .iter()
        .find(|entry| entry.kind() == ActivityKind::Render)
        .unwrap();
    assert_eq!(render.images, Some(8));

    let last = feed.last().unwrap().n;
    assert_eq!(client.activity(last).await.unwrap().len(), 1);
    assert!(client.activity(last + 1).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_data_scene_says_how_far_it_is_ahead_of_its_render() {
    let (_fake, client) = fake().await;
    let vignettes = client.vignettes().await.unwrap();
    assert!(vignettes[..5].iter().all(|v| v.render_state.is_none()));
    let state = vignettes[5].render_state.as_ref().unwrap();
    assert_eq!(state.scene_rev, "rev_7873a68a9ba5");
    assert_eq!(state.render_rev.as_deref(), Some("rev_2ee5d3d9813e"));
    assert_eq!(state.behind, Some(3));
    assert_eq!(state.changes, ["c9", "c10", "c11"]);
}

#[tokio::test]
async fn the_places_are_zones_then_assembled_places_then_studies() {
    let (_fake, client) = fake().await;
    let places = client.places().await.unwrap();
    assert_eq!(places.len(), 32);
    let kinds: Vec<PlaceKind> = places.iter().map(|place| place.kind).collect();
    let mut sorted = kinds.clone();
    sorted.sort_by_key(|kind| match kind {
        PlaceKind::Zone => 0,
        PlaceKind::Place => 1,
        _ => 2,
    });
    assert_eq!(kinds, sorted, "zones, then places, then studies");
    let zones: Vec<&str> = places
        .iter()
        .filter(|place| place.kind == PlaceKind::Zone)
        .filter_map(|place| place.zone.as_deref())
        .collect();
    assert_eq!(zones, ["C", "D", "D", "F", "F", "G"]);
    let creux = places
        .iter()
        .find(|place| place.name == "g-creux-des-verriers")
        .unwrap();
    assert_eq!(creux.short_title, "Le Creux des Verriers");
    assert_eq!(creux.key(), "dedale/g-creux-des-verriers");
    assert_eq!(
        creux.scene,
        "res://ateliers/dedale/g-creux-des-verriers/Visiter.tscn"
    );
    let mill = places
        .iter()
        .find(|place| place.name == "moulin-de-la-basse-vive")
        .unwrap();
    assert_eq!(mill.kind, PlaceKind::Place);
    assert_eq!(mill.style.as_deref(), Some("doux_fleurs"));
    assert_eq!(mill.stations, 36);
    // Two families can hold a place of the same name; the key tells them apart.
    let pre: Vec<String> = places
        .iter()
        .filter(|place| place.name == "pre-d-essai")
        .map(Place::key)
        .collect();
    assert_eq!(
        pre,
        [
            "assemblage_tuiles/pre-d-essai",
            "aubepine_autonome/pre-d-essai"
        ]
    );
}

#[tokio::test]
async fn the_engine_and_the_styles_are_the_games() {
    let (_fake, client) = fake().await;
    let engine = client.engine().await.unwrap();
    assert_eq!(engine.version.as_deref(), Some("4.8.stable"));
    assert!(
        engine
            .editor
            .as_deref()
            .unwrap()
            .ends_with("Godot_v4.8-stable_win64.exe")
    );
    assert!(
        engine
            .project
            .ends_with("advanced-roguelike-prototype\\godot")
    );
    assert!(engine.errors.is_empty());

    let styles = client.styles().await.unwrap();
    let chain: Vec<(&str, Option<&str>)> = styles
        .iter()
        .map(|style| (style.name.as_str(), style.base.as_deref()))
        .collect();
    assert_eq!(
        chain,
        [
            ("doux", Some("jeu")),
            ("doux_fleurs", Some("doux_pre")),
            ("doux_pre", Some("doux_sols")),
            ("doux_sols", Some("doux")),
            ("jeu", None)
        ]
    );
    assert!(styles[1].reason.as_deref().unwrap().contains("17 décembre"));
}

#[tokio::test]
async fn the_project_and_the_short_titles_name_what_lists_show() {
    let (_fake, client) = fake().await;
    let project = client.project().await.unwrap();
    assert_eq!(project.name, "Advanced Roguelike Prototype");
    assert_eq!(project.branch.as_deref(), Some("codex/aubepine-sandbox"));
    assert_eq!(project.commit.as_deref(), Some("8a1a2d7"));
    assert_eq!(project.modified, Some(true));

    let vignettes = client.vignettes().await.unwrap();
    assert_eq!(vignettes[1].short_title, "V02 · Le Moutier de la reculée");
    assert_eq!(vignettes[5].short_title, "V06 · Le moulin de la Basse-Vive");
}

#[tokio::test]
async fn an_entity_brings_every_parameter_it_sets() {
    let (_fake, client) = fake().await;
    let noyer = client.entity(SCENE, "noyer").await.unwrap();
    assert_eq!(
        (noyer.id.as_str(), noyer.kind.as_str()),
        ("noyer", "feuillu")
    );
    assert_eq!(noyer.name, "Le vieux noyer");
    assert!(!noyer.params.contains_key("kind"));
    assert_eq!(noyer.numbers("at"), Some(vec![6.0, 36.0]));
    assert_eq!(noyer.numbers("penche"), Some(vec![-1.0, -0.6]));
    assert_eq!(noyer.numbers("h"), Some(vec![10.0]));
    assert_eq!(noyer.numbers("feuillage"), Some(vec![0.16, 0.28, 0.12]));
    assert_eq!(noyer.params["repoussoir"], serde_json::Value::Bool(true));
    assert_eq!(noyer.numbers("repoussoir"), None);

    let path = client.entity(SCENE, "chemin-de-la-butte").await.unwrap();
    assert_eq!(path.params["points"].as_array().map(Vec::len), Some(5));
    assert_eq!(
        path.numbers("points"),
        None,
        "a list of points is not one vector"
    );

    let barn = client.entity(SCENE, "grange").await.unwrap();
    assert_eq!(barn.params["matiere_toit"], "chaume");
}

#[tokio::test]
async fn the_queue_and_the_verdicts_are_empty_today() {
    let (_fake, client) = fake().await;
    assert!(client.jobs().await.unwrap().is_empty());
    assert!(client.verdicts().await.unwrap().is_empty());
}

#[tokio::test]
async fn an_image_is_its_png_file() {
    let (fake, client) = fake().await;
    let bytes = client
        .image(SCENE, LATEST, "matin-de-brume__arrivee.png")
        .await
        .unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let missing = client.image(SCENE, LATEST, "minuit__arrivee.png").await;
    assert!(
        matches!(missing, Err(ServiceError::NotFound { .. })),
        "{missing:?}"
    );
    assert!(fake.requests().contains(&format!(
        "GET /img/{SCENE}/{LATEST}/matin-de-brume__arrivee.png"
    )));
}

#[tokio::test]
async fn failures_are_typed() {
    let (mut fake, client) = fake().await;
    // A route the service does not have.
    let unknown = client.history("v01_tour_de_guet").await.unwrap_err();
    assert!(
        matches!(unknown, ServiceError::NotFound { .. }),
        "{unknown}"
    );

    fake.fail_with(Some(500));
    let failed = client.vignettes().await.unwrap_err();
    assert!(
        matches!(&failed, ServiceError::Status { status: 500, detail, .. } if detail == "injected failure"),
        "{failed}"
    );
    assert!(!failed.is_unreachable());
    fake.fail_with(None);
    client.probe().await.unwrap();

    fake.stop();
    // Let the listener close.
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    let gone = Client::new(fake.url(), &Config::probe())
        .unwrap()
        .vignettes()
        .await
        .unwrap_err();
    assert!(gone.is_unreachable(), "{gone}");
    assert!(gone.to_string().contains("listing the vignettes"), "{gone}");
}

#[tokio::test]
async fn a_cost_is_the_place_measured_at_every_station() {
    use service::model::CostVerdict;
    let (_fake, client) = fake().await;
    let costs = client.costs().await.unwrap();
    let creux = costs
        .iter()
        .find(|cost| cost.place == "g-creux-des-verriers")
        .expect("the Creux des Verriers was measured");
    assert_eq!(creux.rows.len(), 17);
    assert_eq!(creux.resolution, (1280, 720));
    assert_eq!(creux.verdict, CostVerdict::UnderFloor);
    // The place's verdict is its worst station's p99.
    let worst = creux
        .rows
        .iter()
        .max_by(|a, b| a.frame_ms_p99.total_cmp(&b.frame_ms_p99))
        .unwrap();
    assert_eq!(worst.id, creux.worst.id);
    assert_eq!(worst.frame_ms_p99, creux.worst_p99_ms);
    assert!(
        creux
            .rows
            .iter()
            .all(|row| row.frame_ms_median <= row.frame_ms_p99 && row.primitives > 0.0)
    );
}

/// A revert names its actor, carries the person's token only for the
/// person, and reads the service's refusals with their code and repair.
#[tokio::test]
async fn a_revert_is_written_as_its_writer_and_refusals_are_explained() {
    use service::{PERSON, READ_ONLY, Writer};
    let (fake, client) = fake().await;
    // Without a writer, nothing is sent.
    let error = client
        .revert("v06_moulin_pastorale", "c11")
        .await
        .unwrap_err();
    assert!(
        matches!(&error, ServiceError::Refused { code, .. } if code == READ_ONLY),
        "{error}"
    );
    assert!(fake.written().is_empty());

    fake.set_joueur_token(Some("secret"));
    let person = client.clone().writing_as(Writer {
        actor: PERSON.into(),
        token: Some("secret".into()),
    });
    let reverted = person.revert("v06_moulin_pastorale", "c11").await.unwrap();
    assert_eq!(reverted.change.id, "c12");
    assert_eq!(reverted.change.label, "annule « le style « doux_fleurs » »");
    assert_eq!(reverted.job.unwrap().name, "v06_moulin_pastorale");
    let written = fake.written();
    assert_eq!(written[0].path, "/api/scenes/v06_moulin_pastorale/revert");
    assert_eq!(written[0].body["actor"], "joueur");
    assert_eq!(written[0].body["id"], "c11");

    // A later change touched the same key: refused, with how to repair it.
    let error = person
        .revert("v06_moulin_pastorale", "c10")
        .await
        .unwrap_err();
    let ServiceError::Refused {
        code,
        detail,
        repair,
        ..
    } = &error
    else {
        panic!("{error}");
    };
    assert_eq!(code, "REVERT_CONFLIT");
    // The sentence alone: the code and the repair come apart.
    assert!(detail.starts_with("scène.style a changé"), "{detail}");
    assert!(!detail.contains("Réparation"), "{detail}");
    assert!(repair.as_deref().unwrap().starts_with("annuler d'abord"));

    // A revision means its latest change; an unknown one is refused.
    let error = person
        .revert("v06_moulin_pastorale", "c99")
        .await
        .unwrap_err();
    assert!(
        matches!(&error, ServiceError::Refused { code, .. } if code == "CHANGEMENT_INCONNU"),
        "{error}"
    );

    // An agent names itself and needs no token.
    let agent = client.writing_as(Writer {
        actor: "Main".into(),
        token: None,
    });
    agent
        .revert("v06_moulin_pastorale", "rev_7873a68a9ba5")
        .await
        .unwrap();
    assert_eq!(fake.written()[1].body["actor"], "Main");
}

/// The scene's Undo and Redo: the Outliner names the change each would
/// revert, Undo reverts it, and a Redo with nothing undone is refused with
/// its code and repair.
#[tokio::test]
async fn undo_and_redo_are_named_by_the_outliner_and_written() {
    use service::model::StepKind;
    use service::{READ_ONLY, Writer};
    let (fake, client) = fake().await;
    let scene = client.scene("v06_moulin_pastorale").await.unwrap().unwrap();
    let undo = scene.undo.as_ref().unwrap();
    assert_eq!(undo.id, "c11");
    assert_eq!(undo.label, "le style « doux_fleurs »");
    assert!(scene.redo.is_none());
    assert_eq!(StepKind::Undo.of(&scene), Some(undo));

    let error = client
        .step("v06_moulin_pastorale", StepKind::Undo)
        .await
        .unwrap_err();
    assert!(
        matches!(&error, ServiceError::Refused { code, .. } if code == READ_ONLY),
        "{error}"
    );
    let agent = client.writing_as(Writer {
        actor: "Main".into(),
        token: None,
    });
    let undone = agent
        .step("v06_moulin_pastorale", StepKind::Undo)
        .await
        .unwrap();
    assert_eq!(undone.change.label, "annule « le style « doux_fleurs » »");
    assert_eq!(
        fake.written()[0].path,
        "/api/scenes/v06_moulin_pastorale/undo"
    );
    let error = agent
        .step("v06_moulin_pastorale", StepKind::Redo)
        .await
        .unwrap_err();
    let ServiceError::Refused { code, repair, .. } = &error else {
        panic!("{error}");
    };
    assert_eq!(code, "RIEN_A_REFAIRE");
    assert!(repair.is_some());
}

/// A verdict on a run is written as its writer, on the whole run or on one
/// light and view, and listed after the recorded ones.
#[tokio::test]
async fn a_verdict_on_a_run_is_written_and_listed() {
    use service::model::Choice;
    use service::{PERSON, Writer};
    let (fake, client) = fake().await;
    fake.set_joueur_token(Some("secret"));
    let person = client.clone().writing_as(Writer {
        actor: PERSON.into(),
        token: Some("secret".into()),
    });
    let given = person
        .verdict(
            SCENE,
            LATEST,
            Choice::Keep,
            "la brume lit le moulin",
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(given.actor, "joueur");
    assert_eq!(given.choice, Choice::Keep);
    assert_eq!(given.light, None);
    let one = person
        .verdict(
            SCENE,
            LATEST,
            Choice::Rework,
            "",
            Some("fin-d-apres-midi"),
            Some("arrivee"),
        )
        .await
        .unwrap();
    assert_eq!(one.light.as_deref(), Some("fin-d-apres-midi"));
    assert_eq!(one.view.as_deref(), Some("arrivee"));
    let written = fake.written();
    assert_eq!(written[0].path, "/api/verdict");
    assert_eq!(written[0].body["choice"], "garder");
    assert_eq!(written[1].body["variant"], "fin-d-apres-midi");
    let listed = client.verdicts().await.unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[1].choice, Choice::Rework);

    // An agent writes under its own name, never the person's.
    let agent = client.clone().writing_as(Writer {
        actor: "Fil de l'outil".into(),
        token: None,
    });
    let theirs = agent
        .verdict(SCENE, LATEST, Choice::Reject, "", None, None)
        .await
        .unwrap();
    assert_eq!(theirs.actor, "Fil de l'outil");
    // Saying `joueur` without the token is refused.
    let borrowed = client.clone().writing_as(Writer {
        actor: PERSON.into(),
        token: None,
    });
    let error = borrowed
        .verdict(SCENE, LATEST, Choice::Keep, "", None, None)
        .await
        .unwrap_err();
    assert!(
        matches!(
            &error,
            ServiceError::Refused { .. } | ServiceError::Status { .. }
        ),
        "{error}"
    );
}

/// A verdict on a deliverable: the person's sets its state, an agent's is
/// kept apart, an unknown deliverable is refused with its code.
#[tokio::test]
async fn a_verdict_on_a_deliverable_sets_its_state_only_for_the_person() {
    use service::model::{Choice, DeliverableState};
    use service::{PERSON, Writer};
    const MINE: &str = "20261218-085450-c-mine";
    let (fake, client) = fake().await;
    fake.set_joueur_token(Some("secret"));
    let agent = client.clone().writing_as(Writer {
        actor: "Fil de l'outil".into(),
        token: None,
    });
    agent.judge(MINE, Choice::Keep, "lisible").await.unwrap();
    let mine = |all: Vec<service::model::Deliverable>| {
        all.into_iter()
            .find(|deliverable| deliverable.id == MINE)
            .unwrap()
    };
    let after_agent = mine(client.deliverables().await.unwrap());
    assert_eq!(after_agent.state, DeliverableState::Waiting);
    assert_eq!(after_agent.other_verdicts.len(), 1);
    assert_eq!(after_agent.other_verdicts[0].note, "lisible");

    let person = client.clone().writing_as(Writer {
        actor: PERSON.into(),
        token: Some("secret".into()),
    });
    person
        .judge(MINE, Choice::Rework, "la lampe est trop bleue")
        .await
        .unwrap();
    let after_person = mine(client.deliverables().await.unwrap());
    assert_eq!(after_person.state, DeliverableState::Rework);
    assert_eq!(
        after_person
            .verdict
            .as_ref()
            .map(|verdict| verdict.note.as_str()),
        Some("la lampe est trop bleue")
    );

    let error = person
        .judge("20200101-000000-nowhere", Choice::Keep, "")
        .await
        .unwrap_err();
    assert!(
        matches!(&error, ServiceError::Refused { code, .. } if code == "UNKNOWN_DELIVERABLE"),
        "{error}"
    );
}

/// A blind pair shows one view of a study under two runs or lights; the
/// answer is written as its writer and the next pair is another one.
#[tokio::test]
async fn a_blind_pair_is_drawn_answered_and_listed() {
    use service::model::Winner;
    use service::{PERSON, Writer};
    let (fake, client) = fake().await;
    fake.set_joueur_token(Some("secret"));
    let pair = client
        .pair_next(Some(SCENE))
        .await
        .unwrap()
        .expect("the recorded runs have a view under two lights");
    assert_eq!(pair.left.name, SCENE);
    assert_eq!(pair.left.view, pair.right.view);
    assert_ne!(
        (&pair.left.run, &pair.left.light),
        (&pair.right.run, &pair.right.light)
    );
    assert_eq!(
        pair.left.file,
        format!("{}__{}.png", pair.left.light, pair.left.view)
    );
    let person = client.clone().writing_as(Writer {
        actor: PERSON.into(),
        token: Some("secret".into()),
    });
    let answer = person
        .pair(&pair, Winner::Right, "la brume lit mieux")
        .await
        .unwrap();
    assert_eq!(answer.actor, "joueur");
    assert_eq!(answer.winner, Winner::Right);
    assert_eq!(answer.right, pair.right);
    let next = client.pair_next(Some(SCENE)).await.unwrap().unwrap();
    assert_ne!(next, pair, "an answered pair is not drawn again");
    let listed = client.pairs(Some(SCENE)).await.unwrap();
    assert_eq!(listed.len(), 1);
    assert!(
        client
            .pairs(Some("v01_tour_de_guet"))
            .await
            .unwrap()
            .is_empty()
    );
    let error = person.pair(&pair, Winner::Other, "").await.unwrap_err();
    assert!(
        matches!(
            &error,
            ServiceError::Status { .. } | ServiceError::Refused { .. }
        ),
        "{error}"
    );
}

#[tokio::test]
async fn a_render_is_queued_under_its_writer_and_waits_in_the_queue() {
    use service::model::JobState;
    use service::{PERSON, Writer};
    let (fake, client) = fake().await;
    fake.set_joueur_token(Some("secret"));
    // The player's name without the token is refused, and nothing waits.
    let borrowed = client.clone().writing_as(Writer {
        actor: PERSON.into(),
        token: None,
    });
    assert!(borrowed.render(SCENE).await.is_err());
    assert!(client.jobs().await.unwrap().is_empty());
    let agent = client.clone().writing_as(Writer {
        actor: "Fil de l'outil".into(),
        token: None,
    });
    let job = agent.render(SCENE).await.unwrap();
    assert_eq!(job.name, SCENE);
    assert_eq!(job.state, JobState::Waiting);
    assert_eq!(job.actor.as_deref(), Some("Fil de l'outil"));
    let written = fake.written();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].path, "/api/render");
    assert_eq!(written[0].body["name"], SCENE);
    let queue = client.jobs().await.unwrap();
    assert_eq!(queue.len(), 1);
    assert_eq!(queue[0].id, job.id);
    assert_eq!(queue[0].state, JobState::Waiting);
}

#[tokio::test]
async fn a_style_is_given_from_the_revision_read_and_refused_otherwise() {
    use service::{PERSON, ServiceError, Writer};
    let (fake, client) = fake().await;
    fake.set_joueur_token(Some("secret"));
    let rev = client.scene(SCENE).await.unwrap().unwrap().rev;
    let agent = client.clone().writing_as(Writer {
        actor: "Fil de l'outil".into(),
        token: None,
    });
    let code = |result: Result<_, ServiceError>| match result {
        Err(ServiceError::Refused { code, .. }) => code,
        other => panic!("not refused: {other:?}"),
    };
    // An agent must say which revision it read, and the scene must be there.
    assert_eq!(
        code(agent.style(SCENE, "doux", None).await),
        "EXPECT_REQUIS"
    );
    assert_eq!(
        code(agent.style(SCENE, "doux", Some("rev_000000000000")).await),
        "REVISION_PERIMEE"
    );
    assert_eq!(
        code(agent.style(SCENE, "nulle_part", Some(&rev)).await),
        "STYLE_INCONNU"
    );
    assert!(fake.written().is_empty());
    let styled = agent.style(SCENE, "doux", Some(&rev)).await.unwrap();
    assert_eq!(styled.change.label, "le style « doux »");
    assert_eq!(styled.written.as_deref(), Some(&[][..]));
    assert_eq!(styled.job.unwrap().actor.as_deref(), Some("Fil de l'outil"));
    let written = fake.written();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].path, format!("/api/scenes/{SCENE}/style"));
    assert_eq!(written[0].body["expect"], rev);
    // The person may write without a revision, only with the token.
    let person = client.clone().writing_as(Writer {
        actor: PERSON.into(),
        token: Some("secret".into()),
    });
    assert!(person.style(SCENE, "jeu", None).await.is_ok());
}

#[tokio::test]
async fn a_named_change_is_made_from_the_revision_read_and_refused_otherwise() {
    use service::{PERSON, ServiceError, Writer};
    let (fake, client) = fake().await;
    fake.set_joueur_token(Some("secret"));
    let outliner = client.scene(SCENE).await.unwrap().unwrap();
    let (rev, entity) = (outliner.rev.clone(), outliner.entities[0].id.clone());
    let agent = client.clone().writing_as(Writer {
        actor: "Fil de l'outil".into(),
        token: None,
    });
    let code = |result: Result<_, ServiceError>| match result {
        Err(ServiceError::Refused { code, .. }) => code,
        other => panic!("not refused: {other:?}"),
    };
    let set = |id: &str| vec![serde_json::json!({"op": "set", "id": id, "key": "h", "value": 12})];
    assert_eq!(
        code(agent.change(SCENE, "h", &set(&entity), None).await),
        "EXPECT_REQUIS"
    );
    assert_eq!(
        code(
            agent
                .change(SCENE, "h", &set(&entity), Some("rev_000000000000"))
                .await
        ),
        "REVISION_PERIMEE"
    );
    assert_eq!(
        code(
            agent
                .change(SCENE, "h", &set("nulle_part"), Some(&rev))
                .await
        ),
        "ENTITE_INCONNUE"
    );
    assert_eq!(
        code(agent.change(SCENE, "", &set(&entity), Some(&rev)).await),
        "CHANGEMENT_VIDE"
    );
    assert!(fake.written().is_empty());
    let made = agent
        .change(
            SCENE,
            &format!("{entity} h = 12"),
            &set(&entity),
            Some(&rev),
        )
        .await
        .unwrap();
    assert_eq!(made.change.label, format!("{entity} h = 12"));
    assert_eq!(made.change.warnings, Vec::<serde_json::Value>::new());
    assert_eq!(made.job.unwrap().actor.as_deref(), Some("Fil de l'outil"));
    let written = fake.written();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].path, format!("/api/scenes/{SCENE}/change"));
    assert_eq!(written[0].body["expect"], rev);
    assert_eq!(written[0].body["ops"][0]["value"], 12);
    // The person may change without a revision, only with the token.
    let person = client.clone().writing_as(Writer {
        actor: PERSON.into(),
        token: Some("secret".into()),
    });
    assert!(person.change(SCENE, "h", &set(&entity), None).await.is_ok());
}

#[tokio::test]
async fn a_plan_draws_a_scene_or_a_zone_and_a_place_without_one_has_none() {
    use service::model::ShapeForm;
    let (_fake, client) = fake().await;
    let plan = client
        .plan(SCENE)
        .await
        .unwrap()
        .expect("V06 is a data scene");
    let scene = client.scene(SCENE).await.unwrap().unwrap();
    assert_eq!(plan.rev, scene.rev);
    assert_eq!(plan.ground.cells.len(), plan.ground.cols * plan.ground.rows);
    // A building is named on the plan, a tree is not.
    let shape = |id: &str| plan.shapes.iter().find(|shape| shape.entity == id).unwrap();
    assert!(shape("moulin").label && !shape("noyer").label);
    // A zone: its places and links by id, its routes, the game's stations.
    let zone = client
        .place_plan("c-mine")
        .await
        .unwrap()
        .expect("the mine is a zone");
    assert!(zone.rev.starts_with("zone_"));
    let camp = zone
        .shapes
        .iter()
        .find(|shape| shape.entity == "camp")
        .unwrap();
    assert_eq!(camp.form, ShapeForm::Circle);
    assert!(camp.label && camp.height.is_some());
    assert!(
        zone.shapes
            .iter()
            .any(|shape| shape.route.as_deref() == Some("main") && shape.form == ShapeForm::Line)
    );
    let station = zone.views.iter().find(|view| view.name == "camp").unwrap();
    assert!(!station.label, "the camp's place names it already");
    assert_eq!(zone.views.len(), 13);
    assert_eq!(client.place_plan("nulle-part").await.unwrap(), None);
}
