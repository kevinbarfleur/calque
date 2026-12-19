//! The library a view test reads: the answers recorded from the real
//! service (`fake-service`'s recordings), put in place without a service.
//!
//! Every vignette, the runs, run details, scenes and changes recorded for
//! each, the feed, the verdicts, the costs, the deliverables, the game's
//! places, its engine,
//! the styles and the jobs are read as the client reads them. The
//! renders themselves were not recorded: each image of the runs recorded
//! for the board is the fake's generated picture, decoded as the library
//! decodes a render.

use super::{Content, EntityKey, ImageKey, Library, Load, PlaceData, PlanRead, Status};
use fake_service::Recordings;
use gpui_kit::{App, Image, ImageFormat};
use serde::de::DeserializeOwned;
use service::model::{EntityDetail, Outliner, Plan as ScenePlan, RunDetail, Vignette};
use std::collections::HashMap;
use std::sync::Arc;

/// The vignette whose board the tests read: a data scene with two lights,
/// four views and thirteen runs.
pub const SCENE: &str = "v06_moulin_pastorale";
/// Its latest run.
pub const LATEST: &str = "20261217-031606-946";
/// A vignette that is a recipe.
pub const RECIPE: &str = "v01_tour_de_guet";

fn recordings() -> Recordings {
    Recordings::built_in().expect("the recordings are readable")
}

fn read<T: DeserializeOwned>(recordings: &Recordings, path: &str) -> Option<T> {
    let body = recordings.body(path)?;
    Some(
        serde_json::from_slice(body)
            .unwrap_or_else(|error| panic!("the recording of {path} does not decode: {error}")),
    )
}

/// The content the service answered when recorded, without images.
pub fn recorded_content() -> Content {
    let recordings = recordings();
    let vignettes: Vec<Vignette> =
        read(&recordings, "/api/vignettes").expect("the vignettes are recorded");
    let mut places = HashMap::new();
    let mut entities = HashMap::new();
    let mut plans = HashMap::new();
    for vignette in &vignettes {
        let name = &vignette.name;
        let Some(runs) =
            read::<Vec<service::model::Run>>(&recordings, &format!("/api/vignettes/{name}/runs"))
        else {
            continue;
        };
        let details: Vec<RunDetail> = runs
            .iter()
            .filter_map(|run| {
                read(
                    &recordings,
                    &format!("/api/vignettes/{name}/runs/{}", run.run),
                )
            })
            .collect();
        // As the fake serves it: with the Undo and Redo the recording
        // predates.
        let scene = if vignette.is_scene() {
            recordings
                .served(&format!("/api/scenes/{name}"))
                .map(|body| serde_json::from_slice::<Outliner>(&body).expect("the scene decodes"))
        } else {
            None
        };
        let history = if scene.is_some() {
            read(&recordings, &format!("/api/scenes/{name}/history")).unwrap_or_default()
        } else {
            Vec::new()
        };
        // Each entity of the scene as the client reads it: those recorded,
        // and the fake's 404 for the others; and its plan, when recorded.
        if let Some(scene) = &scene {
            let scene: &Outliner = scene;
            if let Some(plan) = read::<ScenePlan>(&recordings, &format!("/api/scenes/{name}/plan"))
            {
                plans.insert(
                    name.clone(),
                    PlanRead {
                        asked: scene.rev.clone(),
                        plan: Load::Ready(Arc::new(plan)),
                    },
                );
            }
            for entity in &scene.entities {
                let id = &entity.id;
                let path = format!("/api/scenes/{name}/entity/{id}");
                let load = match read::<EntityDetail>(&recordings, &path) {
                    Some(detail) => Load::Ready(Arc::new(detail)),
                    None => Load::Failed(format!(
                        "reading the entity {id} of {name}: not found (unknown endpoint)"
                    )),
                };
                entities.insert(EntityKey::new(name, id), load);
            }
        }
        places.insert(
            name.clone(),
            PlaceData::ready(runs, details, scene, history),
        );
    }
    let mut content = Content::empty(Status::Live);
    content.vignettes = Load::Ready(Arc::new(vignettes));
    content.places = places;
    content.entities = entities;
    content.plans = plans;
    content.project = Load::Ready(Arc::new(
        read(&recordings, "/api/project").expect("the project is recorded"),
    ));
    content.feed =
        Arc::new(read(&recordings, "/api/activity?after=0").expect("the feed is recorded"));
    content.feed_load = Load::Ready(());
    content.verdicts = Load::Ready(Arc::new(
        read(&recordings, "/api/verdicts").expect("the verdicts are recorded"),
    ));
    // No blind pair had been answered when the recordings were made.
    content.pairs = Load::Ready(Arc::new(Vec::new()));
    content.costs = Load::Ready(Arc::new(
        read(&recordings, "/api/costs").expect("the costs are recorded"),
    ));
    content.deliverables = Load::Ready(Arc::new(
        read(&recordings, "/api/deliverables").expect("the deliverables are recorded"),
    ));
    content.game_places = Load::Ready(Arc::new(
        read(&recordings, "/api/places").expect("the places are recorded"),
    ));
    // The plans of the zones recorded, asked at the place's date as the Map
    // asks them.
    let zones: Vec<(String, String)> = content
        .game_places
        .ready()
        .map(|places| {
            places
                .iter()
                .map(|place| {
                    let modified = place.modified.unwrap_or_default().to_string();
                    (place.name.clone(), modified)
                })
                .collect()
        })
        .unwrap_or_default();
    for (name, modified) in zones {
        if let Some(plan) = read::<ScenePlan>(&recordings, &format!("/api/places/{name}/plan")) {
            content.place_plans.insert(
                name,
                PlanRead {
                    asked: modified,
                    plan: Load::Ready(Arc::new(plan)),
                },
            );
        }
    }
    content.engine = Load::Ready(Arc::new(
        read(&recordings, "/api/engine").expect("the engine is recorded"),
    ));
    content.styles = Load::Ready(Arc::new(
        read(&recordings, "/api/styles").expect("the styles are recorded"),
    ));
    content.jobs = Load::Ready(Arc::new(
        read(&recordings, "/api/jobs").expect("the jobs are recorded"),
    ));
    content
}

/// The recorded content, with the images of every recorded run decoded.
pub fn recorded(cx: &mut App) -> Library {
    let mut content = recorded_content();
    let mut images = HashMap::new();
    for (name, place) in &content.places {
        for (run, detail) in &place.details {
            let Some(detail) = detail.ready() else {
                continue;
            };
            for file in &detail.images {
                let bytes = fake_service::image(file);
                let decoded = Image::from_bytes(ImageFormat::Png, bytes)
                    .to_image_data(cx.svg_renderer())
                    .expect("the fake's image decodes");
                images.insert(ImageKey::new(name, run, file), Load::Ready(decoded));
            }
        }
    }
    content.images = images;
    let mut library = Library::fixed(Status::Live);
    *library.content_mut() = content;
    library
}

/// A library whose service does not answer and never did.
pub fn unreachable() -> Library {
    Library::fixed(Status::Unreachable {
        reason: "error sending request for url (http://127.0.0.1:47830/api/vignettes): \
                 the connection was refused"
            .to_string(),
        since: 0,
    })
}
