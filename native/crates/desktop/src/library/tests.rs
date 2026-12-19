use super::fixture::{LATEST, RECIPE, SCENE, recorded_content};
use super::{Content, Load, Status, keep};
use service::ServiceError;

#[test]
fn the_recordings_hold_what_the_views_show() {
    let content = recorded_content();
    let vignettes = content.vignettes.ready().unwrap();
    assert_eq!(vignettes.len(), 6);
    let place = content.place(SCENE).unwrap();
    let runs = place.runs.ready().unwrap();
    assert_eq!(runs.len(), 13);
    assert_eq!(runs[0].run, LATEST);
    let detail = content.run(SCENE, LATEST).unwrap().ready().unwrap();
    assert_eq!(detail.lights, ["fin-d-apres-midi", "matin-de-brume"]);
    assert_eq!(detail.views[0], "arrivee");
    assert_eq!(detail.views.len(), 4);
    let scene = place.scene.ready().unwrap().as_ref().unwrap();
    assert_eq!(scene.entities.len(), 22);
    assert_eq!(place.history.ready().unwrap().len(), 11);
    // A recipe has no scene, and no changes.
    let recipe = content.place(RECIPE).unwrap();
    assert_eq!(recipe.scene.ready(), Some(&None));
    assert!(recipe.history.ready().unwrap().is_empty());
    assert_eq!(content.feed.len(), 40);
    assert!(content.verdicts.ready().unwrap().is_empty());
}

#[test]
fn a_failed_read_again_keeps_what_shows() {
    let mut load = Load::Ready(3);
    let gone = ServiceError::Transport {
        operation: "listing the vignettes".into(),
        detail: "refused".into(),
    };
    keep(&mut load, Err(gone.clone()));
    assert_eq!(load, Load::Ready(3));
    let mut first: Load<i32> = Load::Loading;
    keep(&mut first, Err(gone));
    assert!(first.failure().is_some());
    keep(&mut first, Ok(4));
    assert_eq!(first, Load::Ready(4));
}

#[test]
fn the_report_says_why_the_service_does_not_answer() {
    let content = Content::empty(Status::Unreachable {
        reason: "refused".into(),
        since: 0,
    });
    let state = content.control_state();
    assert_eq!(state["status"], "unreachable");
    assert_eq!(state["sentence"], "refused");
    assert_eq!(content.sentence().as_deref(), Some("refused"));
    assert!(content.advice().contains("LEVELSMITH_PROJECT"));
}

/// An agent never writes as the person: a name given wins, a background
/// application is an agent, and the person needs the owned service's token.
#[test]
fn the_application_writes_as_the_person_only_with_the_token() {
    use super::{UNNAMED_AGENT, writer};
    let token = || Some("secret".to_string());
    let named = writer(Some("Fil de l'outil".into()), false, token()).unwrap();
    assert_eq!(named.actor, "Fil de l'outil");
    assert_eq!(named.token, None);
    let background = writer(None, true, token()).unwrap();
    assert_eq!(background.actor, UNNAMED_AGENT);
    assert_eq!(background.token, None);
    let person = writer(Some("  ".into()), false, token()).unwrap();
    assert_eq!(person.actor, service::PERSON);
    assert_eq!(person.token, token());
    // A service named by LEVELSMITH_SERVICE_URL has no token from us.
    assert_eq!(writer(None, false, None), None);
}

/// What the application cannot write, and why.
#[test]
fn a_write_waits_for_the_service_and_for_the_last_write() {
    use super::Writes;
    use crate::commands::{WRITES_NOT_BELIEVED, WRITES_UNKNOWN, WRITING};
    let mut content = recorded_content();
    content.writes = Writes::Unknown;
    assert_eq!(content.write_refusal(), Some(WRITES_UNKNOWN));
    content.writes = Writes::NotBelieved;
    assert_eq!(content.write_refusal(), Some(WRITES_NOT_BELIEVED));
    content.writes = Writes::As("joueur".into());
    assert_eq!(content.write_refusal(), None);
    content.writing = Some((SCENE.into(), "c11".into()));
    assert_eq!(content.write_refusal(), Some(WRITING));
}

/// A run read while it rendered had no images: once the feed says its
/// render ended, it is forgotten, to be read again; a run whose render only
/// started is kept.
#[test]
fn a_run_whose_render_ended_is_read_again() {
    use service::model::ActivityEntry;
    let mut content = recorded_content();
    assert!(content.run(SCENE, LATEST).is_some());
    let entry = |kind: &str| -> ActivityEntry {
        serde_json::from_value(serde_json::json!({
            "n": 99, "actor": "Main", "kind": kind, "name": SCENE, "run": LATEST,
        }))
        .unwrap()
    };
    content.forget_rendered_runs(&[entry("render-start")]);
    assert!(content.run(SCENE, LATEST).is_some());
    content.forget_rendered_runs(&[entry("render")]);
    assert!(content.run(SCENE, LATEST).is_none());
}
