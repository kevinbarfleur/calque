//! The service's content as the window shows it: one long-lived model the
//! views read, fed by the service's client.
//!
//! # Connection
//!
//! At launch the library looks for the service on the background runtime
//! (`service::discover`): the address `LEVELSMITH_SERVICE_URL` names, the
//! service already answering on 47830, or a service it starts and owns. The
//! owned service is held here, so it lives as long as the application, and
//! its job object ends it with the application however that ends.
//!
//! [`Status`]: starting (looking, or starting the owned service), live, or
//! unreachable since a moment, with why. The first answer makes it live;
//! a request that does not reach the service makes it unreachable. While
//! unreachable it probes the service on every tick, and reads everything
//! again once it answers. [`Library::reconnect`] (the sections' Try again)
//! looks for the service again from the start, and starts a new owned
//! service when the old one has stopped.
//!
//! # Reading
//!
//! Each piece is a [`Load`]: loading, ready, or failed with why. The views
//! ask for what they show (`want_*`), and a piece already asked for is not
//! asked again. The project's places, engine and styles are read once the
//! service is found, and again when a style is applied. Every [`TICK`] the
//! jobs are read again and the feed is read from the entry after the
//! last one seen (`GET /api/activity?after=<n>`), and an entry about a
//! place reads that place's runs, scene and changes again, keeping what
//! shows until the new answer arrives, so a render or a change made
//! elsewhere reaches the window within a tick.
//!
//! Images are read as PNG bytes and decoded on the background executor; the
//! interface thread only draws them. The last [`IMAGE_CACHE`] decoded images
//! are kept, and older ones are dropped from the window's texture atlas.
//!
//! What the views read is [`Content`]: its large parts are shared, so a view
//! copies it at the start of a frame and draws from the copy.
//!
//! # Tests
//!
//! A library with no link to a service ([`Library::fixed`]) holds whatever
//! a test puts in it and reads nothing (`library::fixture`).

#[cfg(test)]
pub mod fixture;
#[cfg(test)]
mod tests;

use crate::commands::{WRITES_NOT_BELIEVED, WRITES_UNKNOWN, WRITING};
use futures::channel::oneshot;
use gpui_kit::{
    App, AppContext as _, Context, Entity, Global, Image, ImageFormat, RenderImage, Task,
};
use serde_json::{Value, json};
use service::model::{
    ActivityEntry, ActivityKind, BlindPair, Change, Choice, CostSweep, Deliverable, Engine,
    EntityDetail, Job, Outliner, PairAnswer, Place, Plan as ScenePlan, Project, Run, RunDetail,
    StepKind, Style, Verdict, Vignette, Winner,
};
use service::{Client, Config, Found, Origin, OwnedService, Plan, ServiceError};
use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;
use std::ops::Deref;
use std::sync::Arc;
use std::time::Duration;
use ui::time::EpochMs;

/// How often the feed is read, and the service probed while it does not
/// answer.
pub const TICK: Duration = Duration::from_secs(3);
/// How many decoded images are kept: a run's board shows eight, at the
/// render's full size, a few megabytes each.
pub const IMAGE_CACHE: usize = 24;

/// A piece of content on its way.
#[derive(Clone, Debug, PartialEq)]
pub enum Load<T> {
    Loading,
    Ready(T),
    /// It could not be read, and why.
    Failed(String),
}

impl<T> Load<T> {
    pub fn ready(&self) -> Option<&T> {
        match self {
            Self::Ready(value) => Some(value),
            _ => None,
        }
    }

    pub fn is_loading(&self) -> bool {
        matches!(self, Self::Loading)
    }

    pub fn failure(&self) -> Option<&str> {
        match self {
            Self::Failed(why) => Some(why),
            _ => None,
        }
    }

    /// Its state in the control surface's report.
    pub fn key(&self) -> &'static str {
        match self {
            Self::Loading => "loading",
            Self::Ready(_) => "ready",
            Self::Failed(_) => "failed",
        }
    }
}

/// Whether the service answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Looking for the service, or starting one.
    Starting,
    Live,
    /// It does not answer: why, and since when.
    Unreachable {
        reason: String,
        since: EpochMs,
    },
}

impl Status {
    pub fn key(&self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Live => "live",
            Self::Unreachable { .. } => "unreachable",
        }
    }
}

/// What is read of one place.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaceData {
    /// Its runs, newest first.
    pub runs: Load<Arc<Vec<Run>>>,
    /// Its runs' lights, views and images, by run.
    pub details: HashMap<String, Load<Arc<RunDetail>>>,
    /// Its Outliner; `None` for a recipe.
    pub scene: Load<Option<Arc<Outliner>>>,
    /// Its named changes, oldest first; none for a recipe.
    pub history: Load<Arc<Vec<Change>>>,
}

impl PlaceData {
    fn loading() -> Self {
        Self {
            runs: Load::Loading,
            details: HashMap::new(),
            scene: Load::Loading,
            history: Load::Loading,
        }
    }

    /// A place read whole, as a test gives it.
    #[cfg(test)]
    pub fn ready(
        runs: Vec<Run>,
        details: Vec<RunDetail>,
        scene: Option<Outliner>,
        history: Vec<Change>,
    ) -> Self {
        Self {
            runs: Load::Ready(Arc::new(runs)),
            details: details
                .into_iter()
                .map(|detail| (detail.run.clone(), Load::Ready(Arc::new(detail))))
                .collect(),
            scene: Load::Ready(scene.map(Arc::new)),
            history: Load::Ready(Arc::new(history)),
        }
    }
}

/// One image of one run, or of one deliverable.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImageKey {
    /// The vignette, or nothing for a deliverable's image.
    pub name: String,
    /// The run, or the deliverable's id.
    pub run: String,
    pub file: String,
    /// Whether it is a deliverable's image (`/deliverable-img/<id>/<file>`).
    pub delivered: bool,
}

impl ImageKey {
    pub fn new(name: &str, run: &str, file: &str) -> Self {
        Self {
            name: name.to_string(),
            run: run.to_string(),
            file: file.to_string(),
            delivered: false,
        }
    }

    /// An image of the deliverable `id`: a station's capture before or
    /// after, or its board.
    pub fn deliverable(id: &str, file: &str) -> Self {
        Self {
            name: String::new(),
            run: id.to_string(),
            file: file.to_string(),
            delivered: true,
        }
    }
}

/// What the views read of the library.
#[derive(Clone)]
pub struct Content {
    pub status: Status,
    pub origin: Option<Origin>,
    pub address: Option<String>,
    /// The process id of the service the application started, while it runs.
    pub pid: Option<u32>,
    pub reconnects: u64,
    pub vignettes: Load<Arc<Vec<Vignette>>>,
    pub places: HashMap<String, PlaceData>,
    /// The feed, oldest first.
    pub feed: Arc<Vec<ActivityEntry>>,
    pub feed_load: Load<()>,
    pub verdicts: Load<Arc<Vec<Verdict>>>,
    /// The answers on blind pairs, oldest first (`/api/pairs`).
    pub pairs: Load<Arc<Vec<PairAnswer>>>,
    /// The places' measured costs, oldest first (`/api/costs`).
    pub costs: Load<Arc<Vec<CostSweep>>>,
    /// What agents handed over, newest first (`/api/deliverables`).
    pub deliverables: Load<Arc<Vec<Deliverable>>>,
    /// A verdict under way: on a deliverable, by its id, or on a run, as
    /// `<study>/<run>`.
    pub judging: Option<String>,
    /// The blind pairs judged on one study, while the board shows them.
    pub pairing: Option<Pairing>,
    /// A render being queued, by its study, until the core answers.
    pub queueing: Option<String>,
    /// Whom the application's writes are made by, once the service is found.
    pub writes: Writes,
    /// The write under way, as `(scene, change)` for a revert.
    pub writing: Option<(String, String)>,
    /// The zones, assembled places and studies of the game (`/api/places`).
    pub game_places: Load<Arc<Vec<Place>>>,
    /// The game project: its name, branch and commit.
    pub project: Load<Arc<Project>>,
    /// The game's Godot engine.
    pub engine: Load<Arc<Engine>>,
    /// The styles of the style layer.
    pub styles: Load<Arc<Vec<Style>>>,
    /// The renders waiting or running in the service's queue.
    pub jobs: Load<Arc<Vec<Job>>>,
    pub images: HashMap<ImageKey, Load<Arc<RenderImage>>>,
    /// Entities read with their parameters, by scene and id. A scene read
    /// at a new revision drops its entities, which are read again.
    pub entities: HashMap<EntityKey, Load<Arc<EntityDetail>>>,
    /// The plans of the data scenes the Map showed, by scene.
    pub plans: HashMap<String, PlanRead>,
    /// The plans of the zones the Map showed, by the zone's name (without
    /// its family).
    pub place_plans: HashMap<String, PlanRead>,
}

/// What a failed read of a place's plan says when the core has none.
pub const NO_PLACE_PLAN: &str = "no plan of this place";

/// Whose plan the Map reads: a data scene's, or a zone's.
#[derive(Clone, Copy, Debug)]
enum PlanOf {
    Scene,
    Place,
}

impl PlanOf {
    fn plans(self, content: &mut Content) -> &mut HashMap<String, PlanRead> {
        match self {
            Self::Scene => &mut content.plans,
            Self::Place => &mut content.place_plans,
        }
    }

    /// Why there is no plan, when the service has none.
    fn none(self) -> &'static str {
        match self {
            Self::Scene => "not a data scene",
            Self::Place => NO_PLACE_PLAN,
        }
    }
}

/// A scene's plan as read, and the revision last asked for: the plan of an
/// older revision stays drawn until the new one arrives.
#[derive(Clone, Debug)]
pub struct PlanRead {
    pub asked: String,
    pub plan: Load<Arc<ScenePlan>>,
}

/// Blind pairs judged one after another on one study (`pair.start`): the
/// pair the board shows, and the answers given since.
#[derive(Clone, Debug, PartialEq)]
pub struct Pairing {
    pub name: String,
    /// The pair shown, or none once every view has been answered.
    pub pair: Load<Option<BlindPair>>,
    /// The answers given since the first pair, oldest first.
    pub answered: Vec<PairAnswer>,
}

impl Pairing {
    /// The pair shown, once drawn.
    pub fn shown(&self) -> Option<&BlindPair> {
        self.pair.ready().and_then(Option::as_ref)
    }
}

/// One entity of one data scene.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EntityKey {
    pub scene: String,
    pub id: String,
}

impl EntityKey {
    pub fn new(scene: &str, id: &str) -> Self {
        Self {
            scene: scene.to_string(),
            id: id.to_string(),
        }
    }
}

impl Content {
    fn empty(status: Status) -> Self {
        Self {
            status,
            origin: None,
            address: None,
            pid: None,
            reconnects: 0,
            vignettes: Load::Loading,
            places: HashMap::new(),
            feed: Arc::default(),
            feed_load: Load::Loading,
            verdicts: Load::Loading,
            pairs: Load::Loading,
            costs: Load::Loading,
            deliverables: Load::Loading,
            judging: None,
            pairing: None,
            queueing: None,
            writes: Writes::Unknown,
            writing: None,
            game_places: Load::Loading,
            project: Load::Loading,
            engine: Load::Loading,
            styles: Load::Loading,
            jobs: Load::Loading,
            images: HashMap::new(),
            entities: HashMap::new(),
            plans: HashMap::new(),
            place_plans: HashMap::new(),
        }
    }

    /// An entity of a data scene, with its parameters, once asked.
    pub fn entity(&self, scene: &str, id: &str) -> Option<&Load<Arc<EntityDetail>>> {
        self.entities.get(&EntityKey::new(scene, id))
    }

    pub fn vignette(&self, name: &str) -> Option<&Vignette> {
        self.vignettes
            .ready()?
            .iter()
            .find(|vignette| vignette.name == name)
    }

    pub fn place(&self, name: &str) -> Option<&PlaceData> {
        self.places.get(name)
    }

    /// A zone or a place of the game, by its key (`<family>/<name>`).
    pub fn game_place(&self, key: &str) -> Option<&Place> {
        self.game_places
            .ready()?
            .iter()
            .find(|place| place.key() == key)
    }

    /// A style, by its name.
    pub fn style(&self, name: &str) -> Option<&Style> {
        self.styles.ready()?.iter().find(|style| style.name == name)
    }

    /// How many jobs wait or render.
    pub fn active_jobs(&self) -> usize {
        use service::model::JobState;
        self.jobs.ready().map_or(0, |jobs| {
            jobs.iter()
                .filter(|job| matches!(job.state, JobState::Waiting | JobState::Rendering))
                .count()
        })
    }

    pub fn run(&self, name: &str, run: &str) -> Option<&Load<Arc<RunDetail>>> {
        self.places.get(name)?.details.get(run)
    }

    pub fn image(&self, key: &ImageKey) -> Option<&Load<Arc<RenderImage>>> {
        self.images.get(key)
    }

    /// Forgets the runs whose render the entries say ended: each was
    /// perhaps read while it rendered, with none of its images yet, and the
    /// board reads it again when it next shows it.
    pub fn forget_rendered_runs(&mut self, entries: &[ActivityEntry]) {
        for entry in entries {
            if entry.kind() == ActivityKind::Render
                && let (Some(name), Some(run)) = (&entry.name, &entry.run)
                && let Some(place) = self.places.get_mut(name)
            {
                place.details.remove(run);
            }
        }
    }

    /// Why the application cannot write now, if it cannot.
    pub fn write_refusal(&self) -> Option<&'static str> {
        match &self.writes {
            Writes::Unknown => Some(WRITES_UNKNOWN),
            Writes::NotBelieved => Some(WRITES_NOT_BELIEVED),
            Writes::As(_)
                if self.writing.is_some() || self.judging.is_some() || self.queueing.is_some() =>
            {
                Some(WRITING)
            }
            Writes::As(_) => None,
        }
    }

    /// What is wrong, in one sentence, while the service does not answer.
    pub fn sentence(&self) -> Option<String> {
        match &self.status {
            Status::Unreachable { reason, .. } => Some(reason.clone()),
            _ => None,
        }
    }

    /// What the person can do while the service does not answer.
    pub fn advice(&self) -> &'static str {
        match self.origin {
            Some(Origin::Named) => {
                "Check that the service LEVELSMITH_SERVICE_URL names is running, then try again."
            }
            _ => {
                "The application starts the service from the game repository: check that \
                 Python is installed and that the repository is in Documents\\GitHub, or that \
                 LEVELSMITH_PROJECT names it, then try again."
            }
        }
    }

    /// The connection, as `state.get` reports it under `service`.
    pub fn control_state(&self) -> Value {
        json!({
            "status": self.status.key(),
            "origin": self.origin.map(Origin::key),
            "address": self.address,
            "pid": self.pid,
            "sentence": self.sentence(),
            "reconnects": self.reconnects,
            "vignettes": self.vignettes.key(),
            "feed": { "state": self.feed_load.key(), "entries": self.feed.len() },
            "verdicts": self.verdicts.key(),
            "costs": self.costs.key(),
            "deliverables": self.deliverables.key(),
            "judging": self.judging,
            "queueing": self.queueing,
            "writes": match &self.writes {
                Writes::Unknown => Value::Null,
                Writes::As(actor) => json!({ "as": actor }),
                Writes::NotBelieved => json!({ "as": null, "reason": WRITES_NOT_BELIEVED }),
            },
            "writing": self.writing.as_ref().map(|(scene, change)| {
                json!({ "scene": scene, "change": change })
            }),
            "places": self.game_places.key(),
            "project": self.project.key(),
            "engine": self.engine.key(),
            "entities": {
                "ready": self.entities.values().filter(|entity| entity.ready().is_some()).count(),
                "failed": self.entities.values().filter(|entity| entity.failure().is_some()).count(),
            },
            "styles": self.styles.key(),
            "jobs": { "state": self.jobs.key(), "active": self.active_jobs() },
            "images": {
                "decoded": self.images.values().filter(|image| image.ready().is_some()).count(),
                "loading": self.images.values().filter(|image| image.is_loading()).count(),
            },
        })
    }
}

/// Whom the application's writes are made by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Writes {
    /// The service is not found yet.
    Unknown,
    /// As this actor: `joueur` for the person, or an agent's name.
    As(String),
    /// The service was not started by the application: it does not know
    /// the person's token, and the application never writes as anyone else
    /// unless told (`LEVELSMITH_ACTEUR`).
    NotBelieved,
}

/// Names the agent an application started by an agent writes as.
pub const ACTOR_VARIABLE: &str = "LEVELSMITH_ACTEUR";
/// The actor of an application an agent started without naming itself.
pub const UNNAMED_AGENT: &str = "unnamed agent";

/// Whom the application writes as, from what it was started with:
///
/// - `LEVELSMITH_ACTEUR` names the actor: an agent driving the application
///   with `appctl` writes under its own name, as on the command line;
/// - otherwise, an application in background mode (`LEVELSMITH_BACKGROUND`),
///   which only tools start, is an unnamed agent;
/// - otherwise the person, `joueur`, with the token the owned service was
///   given; without one (a named service) the application does not write.
///
/// So an agent never writes as the person, even through the window.
pub fn writer(
    actor: Option<String>,
    background: bool,
    token: Option<String>,
) -> Option<service::Writer> {
    let actor = actor.map(|actor| actor.trim().to_string());
    match (actor.filter(|actor| !actor.is_empty()), background, token) {
        (Some(actor), _, _) => Some(service::Writer { actor, token: None }),
        (None, true, _) => Some(service::Writer {
            actor: UNNAMED_AGENT.to_string(),
            token: None,
        }),
        (None, false, Some(token)) => Some(service::Writer {
            actor: service::PERSON.to_string(),
            token: Some(token),
        }),
        (None, false, None) => None,
    }
}

/// The link to the service: the background runtime its requests run on,
/// and the client once the service is found.
struct Link {
    runtime: tokio::runtime::Handle,
    plan: Plan,
    client: Option<Client>,
    owned: Option<OwnedService>,
}

/// The content of the service, as an entity the views observe.
pub struct Library {
    content: Content,
    link: Option<Link>,
    /// Counts the searches for the service: an answer from an older one is dropped.
    generation: u64,
    feed_reading: bool,
    /// The decoded images, oldest first.
    image_order: VecDeque<ImageKey>,
    _ticks: Option<Task<()>>,
}

impl Deref for Library {
    type Target = Content;

    fn deref(&self) -> &Content {
        &self.content
    }
}

struct Shared(Entity<Library>);

impl Global for Shared {}

/// Installs the library the window reads.
pub fn install(library: Library, cx: &mut App) -> Entity<Library> {
    let entity = cx.new(|_| library);
    cx.set_global(Shared(entity.clone()));
    entity
}

/// The library, when the application has one.
pub fn global(cx: &App) -> Option<Entity<Library>> {
    cx.try_global::<Shared>().map(|shared| shared.0.clone())
}

/// A copy of what the views read, or an empty one without a library.
pub fn content(cx: &App) -> Content {
    global(cx).map_or_else(
        || Content::empty(Status::Starting),
        |library| library.read(cx).content.clone(),
    )
}

/// Looks for the service at launch and keeps the content current: the
/// library of the application.
pub fn connect(runtime: tokio::runtime::Handle, plan: Plan, cx: &mut App) -> Entity<Library> {
    let library = install(Library::fixed(Status::Starting), cx);
    library.update(cx, |library, cx| {
        library.link = Some(Link {
            runtime,
            plan,
            client: None,
            owned: None,
        });
        library.discover(cx);
        library.start_ticks(cx);
    });
    library
}

impl Library {
    /// A library that reads nothing: a test fills it.
    pub fn fixed(status: Status) -> Self {
        Self {
            content: Content::empty(status),
            link: None,
            generation: 0,
            feed_reading: false,
            image_order: VecDeque::new(),
            _ticks: None,
        }
    }

    pub fn content(&self) -> &Content {
        &self.content
    }

    /// What a test puts in the library.
    #[cfg(test)]
    pub fn content_mut(&mut self) -> &mut Content {
        &mut self.content
    }
}

/// Asking for content.
impl Library {
    /// Reads a place's runs, scene and changes, once.
    pub fn want_place(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.content.places.contains_key(name) || self.link.is_none() {
            return;
        }
        self.content
            .places
            .insert(name.to_string(), PlaceData::loading());
        self.read_place(name, cx);
    }

    /// Whether the service is found: until then, nothing is asked.
    fn found_service(&self) -> bool {
        self.link.as_ref().is_some_and(|link| link.client.is_some())
    }

    /// Reads a run's lights, views and images, once. Asked before the
    /// service is found, it is asked again by the next frame that shows it.
    pub fn want_run(&mut self, name: &str, run: &str, cx: &mut Context<Self>) {
        if !self.found_service() {
            return;
        }
        let Some(place) = self.content.places.get_mut(name) else {
            return;
        };
        if place.details.contains_key(run) {
            return;
        }
        place.details.insert(run.to_string(), Load::Loading);
        let (wanted_name, wanted_run) = (name.to_string(), run.to_string());
        let (name, run) = (name.to_string(), run.to_string());
        self.request(
            cx,
            move |client| async move { client.run(&wanted_name, &wanted_run).await },
            move |this, result, _| {
                if let Some(place) = this.content.places.get_mut(&name) {
                    place.details.insert(run, fresh(result.map(Arc::new)));
                }
            },
        );
    }

    /// Reads an entity of a data scene with its parameters, once per
    /// revision of the scene. Asked before the service is found, it is asked
    /// again by the next frame that shows it.
    pub fn want_entity(&mut self, scene: &str, id: &str, cx: &mut Context<Self>) {
        let key = EntityKey::new(scene, id);
        if self.content.entities.contains_key(&key) || !self.found_service() {
            return;
        }
        self.content.entities.insert(key.clone(), Load::Loading);
        let wanted = key.clone();
        self.request(
            cx,
            move |client| async move { client.entity(&wanted.scene, &wanted.id).await },
            move |this, result, _| {
                this.content
                    .entities
                    .insert(key, fresh(result.map(Arc::new)));
            },
        );
    }

    /// Reads the plan of the data scene `scene` at its revision `rev`, once
    /// per revision; the plan read before stays until the new one arrives.
    /// Asked before the service is found, it is asked again by the next
    /// frame that shows it.
    pub fn want_plan(&mut self, scene: &str, rev: &str, cx: &mut Context<Self>) {
        self.want_plan_of(PlanOf::Scene, scene, rev, cx);
    }

    /// Reads the plan of the zone `place` (its name, without its family),
    /// once per `modified` of the place, as `want_plan` does.
    pub fn want_place_plan(&mut self, place: &str, modified: &str, cx: &mut Context<Self>) {
        self.want_plan_of(PlanOf::Place, place, modified, cx);
    }

    fn want_plan_of(&mut self, of: PlanOf, name: &str, rev: &str, cx: &mut Context<Self>) {
        if !self.found_service()
            || of
                .plans(&mut self.content)
                .get(name)
                .is_some_and(|read| read.asked == rev)
        {
            return;
        }
        let read = of
            .plans(&mut self.content)
            .entry(name.to_string())
            .or_insert(PlanRead {
                asked: String::new(),
                plan: Load::Loading,
            });
        read.asked = rev.to_string();
        let wanted = name.to_string();
        let owner = name.to_string();
        self.request(
            cx,
            move |client| async move {
                match of {
                    PlanOf::Scene => client.plan(&wanted).await,
                    PlanOf::Place => client.place_plan(&wanted).await,
                }
            },
            move |this, result, _| {
                if let Some(read) = of.plans(&mut this.content).get_mut(&owner) {
                    let plan = result.and_then(|plan| {
                        plan.map(Arc::new)
                            .ok_or_else(|| service::ServiceError::NotFound {
                                operation: format!("reading the plan of {owner}"),
                                detail: of.none().into(),
                            })
                    });
                    keep(&mut read.plan, plan);
                }
            },
        );
    }

    /// Reads and decodes an image, once.
    pub fn want_image(&mut self, key: &ImageKey, cx: &mut Context<Self>) {
        if self.content.images.contains_key(key) || !self.found_service() {
            return;
        }
        self.content.images.insert(key.clone(), Load::Loading);
        let wanted = key.clone();
        let key = key.clone();
        let generation = self.generation;
        self.request(
            cx,
            move |client| async move {
                if wanted.delivered {
                    client.deliverable_image(&wanted.run, &wanted.file).await
                } else {
                    client.image(&wanted.name, &wanted.run, &wanted.file).await
                }
            },
            move |this, result, cx| match result {
                Ok(bytes) => this.decode(key, bytes, generation, cx),
                Err(error) => {
                    this.content
                        .images
                        .insert(key, Load::Failed(error.to_string()));
                }
            },
        );
    }

    /// Looks for the service again from the start.
    pub fn reconnect(&mut self, cx: &mut Context<Self>) {
        self.content.reconnects += 1;
        if self.link.is_some() {
            self.discover(cx);
        } else {
            self.content.status = Status::Starting;
        }
        cx.notify();
    }

    fn decode(&mut self, key: ImageKey, bytes: Vec<u8>, generation: u64, cx: &mut Context<Self>) {
        let renderer = cx.svg_renderer();
        let decoding = cx.background_executor().spawn(async move {
            Image::from_bytes(ImageFormat::Png, bytes)
                .to_image_data(renderer)
                .map_err(|error| error.to_string())
        });
        cx.spawn(async move |this, cx| {
            let decoded = decoding.await;
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                match decoded {
                    Ok(image) => this.keep_image(key, image, cx),
                    Err(error) => {
                        this.content.images.insert(
                            key,
                            Load::Failed(format!("the image could not be decoded: {error}")),
                        );
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn keep_image(&mut self, key: ImageKey, image: Arc<RenderImage>, cx: &mut Context<Self>) {
        self.content.images.insert(key.clone(), Load::Ready(image));
        self.image_order.retain(|kept| *kept != key);
        self.image_order.push_back(key);
        while self.image_order.len() > IMAGE_CACHE {
            let Some(oldest) = self.image_order.pop_front() else {
                break;
            };
            if let Some(Load::Ready(image)) = self.content.images.remove(&oldest) {
                cx.drop_image(image, None);
            }
        }
    }
}

/// Reading from the service.
impl Library {
    /// Runs `call` with the client on the background runtime, then `apply`
    /// with its result here, unless the service was looked for again since.
    fn request<T, Call, Answer>(
        &mut self,
        cx: &mut Context<Self>,
        call: Call,
        apply: impl FnOnce(&mut Self, Result<T, ServiceError>, &mut Context<Self>) + 'static,
    ) where
        T: Send + 'static,
        Call: FnOnce(Client) -> Answer + Send + 'static,
        Answer: Future<Output = Result<T, ServiceError>> + Send + 'static,
    {
        let Some(link) = &self.link else { return };
        let Some(client) = link.client.clone() else {
            return;
        };
        let generation = self.generation;
        let (sender, receiver) = oneshot::channel();
        link.runtime.spawn(async move {
            let _ = sender.send(call(client).await);
        });
        cx.spawn(async move |this, cx| {
            let Ok(result) = receiver.await else { return };
            let _ = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                this.observe(result.as_ref().err(), cx);
                apply(this, result, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// What an answer says of the service: it answers, or it is gone.
    fn observe(&mut self, error: Option<&ServiceError>, cx: &mut Context<Self>) {
        match error {
            None if self.content.status != Status::Live => {
                let returned = matches!(self.content.status, Status::Unreachable { .. });
                self.content.status = Status::Live;
                log::info!(
                    "the service answers on {}",
                    self.content.address.as_deref().unwrap_or("its address")
                );
                if returned {
                    self.read_again(cx);
                }
            }
            Some(error) if error.is_unreachable() => self.lose(error.to_string(), cx),
            _ => {}
        }
    }

    fn lose(&mut self, reason: String, cx: &mut Context<Self>) {
        if let Status::Unreachable { reason: known, .. } = &self.content.status
            && *known == reason
        {
            return;
        }
        log::warn!("the service does not answer: {reason}");
        self.content.status = Status::Unreachable {
            reason,
            since: ui::time::now(cx),
        };
        cx.notify();
    }

    /// Sets whom the application writes as, as discovery does: for tests,
    /// whose library has no service.
    #[cfg(test)]
    pub fn set_writes(&mut self, writes: Writes) {
        self.content.writes = writes;
    }

    /// Reverts the change `change` (its id) of the data scene `scene`: the
    /// service makes a new change that undoes it and renders the scene
    /// again. One write at a time; a toast says how it ended, and the scene,
    /// its changes, the jobs and the feed are read again.
    pub fn revert(&mut self, scene: String, change: String, cx: &mut Context<Self>) {
        self.write(scene, None, change, cx);
    }

    /// The scene's Undo or Redo: the service reverts the change the core
    /// finds for it (`Outliner::undo`, `Outliner::redo`), as [`Self::revert`]
    /// does, with its own toast.
    pub fn step(&mut self, scene: String, kind: StepKind, cx: &mut Context<Self>) {
        // The change it reverts, as last read, to name it while it runs.
        let target = self
            .content
            .places
            .get(&scene)
            .and_then(|place| place.scene.ready().cloned().flatten())
            .and_then(|outliner| kind.of(&outliner).map(|step| step.id.clone()))
            .unwrap_or_else(|| kind.key().to_string());
        self.write(scene, Some(kind), target, cx);
    }

    /// The person's verdict on a deliverable, with a note for the agent:
    /// one write at a time, a toast, then the deliverables and the feed
    /// read again. Only the person's verdict sets a deliverable's state; an
    /// application an agent drives writes under the agent's name, which the
    /// core keeps apart.
    pub fn judge(&mut self, id: String, choice: Choice, note: String, cx: &mut Context<Self>) {
        if self.content.write_refusal().is_some() {
            return;
        }
        self.content.judging = Some(id.clone());
        cx.notify();
        let asked = id.clone();
        let words = match choice {
            Choice::Keep => "Kept",
            Choice::Rework => "Sent back for rework",
            _ => "Rejected",
        };
        self.request(
            cx,
            move |client| async move { client.judge(&asked, choice, &note).await },
            move |this, result, cx| {
                this.content.judging = None;
                match result {
                    Ok(verdict) => {
                        log::info!("judged {id} as {} by {}", words, verdict.actor);
                        // Only the person's verdict sets the state: an
                        // agent's is kept apart, and the toast says so.
                        let mut toast = if verdict.actor == service::PERSON {
                            ui::Toast::success(words).description(id.clone())
                        } else {
                            ui::Toast::info(format!("{words}, as {}", verdict.actor)).description(
                                "Kept apart: only your own verdict sets the deliverable's state.",
                            )
                        }
                        .id("write.judge");
                        if !verdict.note.is_empty() {
                            toast = toast.caption(verdict.note);
                        }
                        ui::toast::show(toast, cx);
                    }
                    Err(error) => {
                        log::warn!("{error}");
                        let detail = match &error {
                            ServiceError::Refused { detail, .. } => detail.clone(),
                            other => other.to_string(),
                        };
                        ui::toast::show(
                            ui::Toast::error("The verdict was not given")
                                .id("write.judge")
                                .description(detail),
                            cx,
                        );
                    }
                }
                this.read_deliverables(cx);
                this.read_feed(cx);
            },
        );
    }

    /// The verdict on a run of the study `name`, on the whole run or on
    /// one light and view: one write at a time, a toast, then the verdicts
    /// and the feed read again. The core records it under the writer's
    /// name, the person's as `joueur`.
    pub fn give_verdict(
        &mut self,
        name: String,
        run: String,
        choice: Choice,
        note: String,
        target: Option<(String, String)>,
        cx: &mut Context<Self>,
    ) {
        if self.content.write_refusal().is_some() {
            return;
        }
        self.content.judging = Some(format!("{name}/{run}"));
        cx.notify();
        let words = match choice {
            Choice::Keep => "Kept",
            Choice::Rework => "Sent back for rework",
            _ => "Rejected",
        };
        let what = match &target {
            Some((light, view)) => format!("{view}, {light}"),
            None => "the whole run".to_string(),
        };
        self.request(
            cx,
            move |client| async move {
                let (light, view) = match &target {
                    Some((light, view)) => (Some(light.as_str()), Some(view.as_str())),
                    None => (None, None),
                };
                client
                    .verdict(&name, &run, choice, &note, light, view)
                    .await
            },
            move |this, result, cx| {
                this.content.judging = None;
                match result {
                    Ok(verdict) => {
                        log::info!(
                            "verdict {} on {}/{} by {}",
                            words,
                            verdict.name,
                            verdict.run,
                            verdict.actor
                        );
                        let mut toast = if verdict.actor == service::PERSON {
                            ui::Toast::success(words).description(what)
                        } else {
                            ui::Toast::info(format!("{words}, as {}", verdict.actor))
                                .description(format!("{what}, written under the agent's name"))
                        }
                        .id("write.verdict");
                        if !verdict.note.is_empty() {
                            toast = toast.caption(verdict.note);
                        }
                        ui::toast::show(toast, cx);
                    }
                    Err(error) => {
                        log::warn!("{error}");
                        let detail = match &error {
                            ServiceError::Refused { detail, .. } => detail.clone(),
                            other => other.to_string(),
                        };
                        ui::toast::show(
                            ui::Toast::error("The verdict was not given")
                                .id("write.verdict")
                                .description(detail),
                            cx,
                        );
                    }
                }
                this.read_verdicts(cx);
                this.read_feed(cx);
            },
        );
    }

    /// Gives the study `scene` the style `style` from the revision `rev`
    /// read: one write at a time, named `style:<style>` while it runs, a
    /// toast that says where it was written, then the scene, the queue and
    /// the feed read again. The core refuses a scene that moved since.
    pub fn choose_style(
        &mut self,
        scene: String,
        style: String,
        rev: String,
        cx: &mut Context<Self>,
    ) {
        if self.content.write_refusal().is_some() {
            return;
        }
        let running = format!("{}{style}", crate::shell::STYLE_WRITE);
        self.content.writing = Some((scene.clone(), running));
        cx.notify();
        let (asked_scene, asked_style) = (scene.clone(), style.clone());
        self.request(
            cx,
            move |client| async move { client.style(&asked_scene, &asked_style, Some(&rev)).await },
            move |this, result, cx| {
                this.content.writing = None;
                match result {
                    Ok(styled) => {
                        let made = styled.change;
                        log::info!("gave {scene} the style {style} as {}", made.id);
                        let places = styled.written.as_ref().map_or(0, Vec::len);
                        // One line: the places dressed from the scene take
                        // the style at once, the scene's render follows.
                        let written = match places {
                            0 => String::new(),
                            1 => String::from("Also in 1 place. "),
                            n => format!("Also in {n} places. "),
                        };
                        let renders = if styled.job.is_some() {
                            "The scene renders again."
                        } else {
                            "The scene is changed."
                        };
                        ui::toast::show(
                            ui::Toast::success(format!("Style {style}"))
                                .id("write.style")
                                .description(format!("{}: {}", made.id, made.label))
                                .caption(format!("{written}{renders}")),
                            cx,
                        );
                    }
                    Err(error) => {
                        log::warn!("{error}");
                        let (detail, repair) = match &error {
                            ServiceError::Refused { detail, repair, .. } => {
                                (detail.clone(), repair.clone())
                            }
                            other => (other.to_string(), None),
                        };
                        let mut toast = ui::Toast::error("The style was not changed")
                            .id("write.style")
                            .description(detail);
                        if let Some(repair) = repair {
                            toast = toast.caption(repair);
                        }
                        ui::toast::show(toast, cx);
                    }
                }
                this.read_place(&scene, cx);
                this.read_jobs(cx);
                this.read_feed(cx);
            },
        );
    }

    /// Sets the parameter `key` of the entity `entity` of the study `scene`
    /// to `value`, from the revision `rev` read: one write at a time, named
    /// `set:<entity>.<key>` while it runs, a toast with the change and what
    /// the scene's critics found, then the scene (its entities with its new
    /// revision), the queue and the feed read again. The core refuses a
    /// scene that moved since and a parameter the entity's kind does not
    /// read.
    pub fn set_param(
        &mut self,
        scene: String,
        entity: String,
        key: String,
        value: serde_json::Value,
        rev: String,
        cx: &mut Context<Self>,
    ) {
        if self.content.write_refusal().is_some() {
            return;
        }
        let running = format!("{}{entity}.{key}", crate::shell::SET_WRITE);
        self.content.writing = Some((scene.clone(), running));
        cx.notify();
        let label = format!("{entity} {key} = {value}");
        let ops =
            vec![serde_json::json!({ "op": "set", "id": entity, "key": key, "value": value })];
        let (asked_scene, asked_label) = (scene.clone(), label);
        self.request(
            cx,
            move |client| async move {
                client
                    .change(&asked_scene, &asked_label, &ops, Some(&rev))
                    .await
            },
            move |this, result, cx| {
                this.content.writing = None;
                match result {
                    Ok(made) => {
                        let change = made.change;
                        log::info!("{scene}: {} as {}", change.label, change.id);
                        let renders = if made.job.is_some() {
                            "The scene renders again."
                        } else {
                            "The scene is changed."
                        };
                        // What the critics found once it was made: a tree
                        // moved in front of a view says so here.
                        let found: Vec<&str> = change
                            .warnings
                            .iter()
                            .filter_map(|warning| warning["detail"].as_str())
                            .collect();
                        let caption = if found.is_empty() {
                            renders.to_string()
                        } else {
                            format!("{renders} The critics: {}", found.join("; "))
                        };
                        ui::toast::show(
                            ui::Toast::success(format!("{} set", crate::shell::param_label(&key)))
                                .id("write.set")
                                .description(format!("{}: {}", change.id, change.label))
                                .caption(caption),
                            cx,
                        );
                    }
                    Err(error) => {
                        log::warn!("{error}");
                        let (detail, repair) = match &error {
                            ServiceError::Refused { detail, repair, .. } => {
                                (detail.clone(), repair.clone())
                            }
                            other => (other.to_string(), None),
                        };
                        let said = crate::shell::param_label(&key);
                        let mut toast = ui::Toast::error(format!("{said} was not set"))
                            .id("write.set")
                            .description(detail);
                        if let Some(repair) = repair {
                            toast = toast.caption(repair);
                        }
                        ui::toast::show(toast, cx);
                    }
                }
                this.read_place(&scene, cx);
                this.read_jobs(cx);
                this.read_feed(cx);
            },
        );
    }

    /// Queues a render of the study `name`: one write at a time, a toast,
    /// then the queue read again; the feed brings its start and its end.
    pub fn render(&mut self, name: String, cx: &mut Context<Self>) {
        if self.content.write_refusal().is_some() {
            return;
        }
        self.content.queueing = Some(name.clone());
        cx.notify();
        self.request(
            cx,
            move |client| async move { client.render(&name).await },
            move |this, result, cx| {
                this.content.queueing = None;
                match result {
                    Ok(job) => {
                        log::info!(
                            "render of {} queued as {} by {:?}",
                            job.name,
                            job.id,
                            job.actor
                        );
                        let title = this.content.vignette(&job.name).map_or_else(
                            || job.name.clone(),
                            |vignette| vignette.short_title().to_string(),
                        );
                        ui::toast::show(
                            ui::Toast::success("Render queued")
                                .id("write.render")
                                .description(format!("{title}: the board shows it once it ends.")),
                            cx,
                        );
                    }
                    Err(error) => {
                        log::warn!("{error}");
                        let detail = match &error {
                            ServiceError::Refused { detail, .. } => detail.clone(),
                            other => other.to_string(),
                        };
                        ui::toast::show(
                            ui::Toast::error("The render was not queued")
                                .id("write.render")
                                .description(detail),
                            cx,
                        );
                    }
                }
                this.read_jobs(cx);
                this.read_feed(cx);
            },
        );
    }

    /// Blind pairs on the study `name`: draws the first one, which the
    /// board shows in place of its render (`pair.start`).
    pub fn start_pairs(&mut self, name: String, cx: &mut Context<Self>) {
        self.content.pairing = Some(Pairing {
            name,
            pair: Load::Loading,
            answered: Vec::new(),
        });
        self.draw_pair(cx);
        cx.notify();
    }

    /// Back to the board's render (`pair.stop`).
    pub fn stop_pairs(&mut self, cx: &mut Context<Self>) {
        self.content.pairing = None;
        cx.notify();
    }

    /// Draws the next pair of the study and asks for its two images.
    fn draw_pair(&mut self, cx: &mut Context<Self>) {
        let Some(name) = self
            .content
            .pairing
            .as_ref()
            .map(|pairing| pairing.name.clone())
        else {
            return;
        };
        if let Some(pairing) = &mut self.content.pairing {
            pairing.pair = Load::Loading;
        }
        let asked = name.clone();
        self.request(
            cx,
            move |client| async move { client.pair_next(Some(&asked)).await },
            move |this, result, cx| {
                let Some(pairing) = this
                    .content
                    .pairing
                    .as_mut()
                    .filter(|pairing| pairing.name == name)
                else {
                    return;
                };
                pairing.pair = match result {
                    Ok(pair) => Load::Ready(pair),
                    Err(error) => Load::Failed(error.to_string()),
                };
                if let Some(pair) = pairing.shown().cloned() {
                    for side in [&pair.left, &pair.right] {
                        this.want_image(&ImageKey::new(&side.name, &side.run, &side.file), cx);
                    }
                }
            },
        );
    }

    /// The answer on the pair shown: one write at a time; then the pair's
    /// two sides are told and the next pair is drawn. The core records it
    /// under the writer's name, the person's as `joueur`.
    pub fn answer_pair(&mut self, winner: Winner, note: String, cx: &mut Context<Self>) {
        if self.content.write_refusal().is_some() {
            return;
        }
        let Some(pair) = self
            .content
            .pairing
            .as_ref()
            .and_then(Pairing::shown)
            .cloned()
        else {
            return;
        };
        self.content.judging = Some(format!("pair:{}", pair.left.name));
        cx.notify();
        self.request(
            cx,
            move |client| async move { client.pair(&pair, winner, &note).await },
            move |this, result, cx| {
                this.content.judging = None;
                match result {
                    Ok(answer) => {
                        log::info!(
                            "blind pair on {} answered {:?} by {}",
                            answer.left.name,
                            answer.winner,
                            answer.actor
                        );
                        if answer.actor != service::PERSON {
                            ui::toast::show(
                                ui::Toast::info(format!("Answered as {}", answer.actor))
                                    .id("write.pair")
                                    .description("Written under the agent's name, not as you."),
                                cx,
                            );
                        }
                        if let Some(pairing) = this
                            .content
                            .pairing
                            .as_mut()
                            .filter(|pairing| pairing.name == answer.left.name)
                        {
                            pairing.answered.push(answer);
                        }
                        this.draw_pair(cx);
                    }
                    Err(error) => {
                        log::warn!("{error}");
                        let detail = match &error {
                            ServiceError::Refused { detail, .. } => detail.clone(),
                            other => other.to_string(),
                        };
                        ui::toast::show(
                            ui::Toast::error("The answer was not given")
                                .id("write.pair")
                                .description(detail),
                            cx,
                        );
                    }
                }
                this.read_feed(cx);
            },
        );
    }

    /// A revert of `change`, or the scene's Undo or Redo: one write at a
    /// time, a toast, and the place, jobs and feed read again.
    fn write(
        &mut self,
        scene: String,
        step: Option<StepKind>,
        change: String,
        cx: &mut Context<Self>,
    ) {
        if self.content.write_refusal().is_some() {
            return;
        }
        self.content.writing = Some((scene.clone(), change.clone()));
        cx.notify();
        let (asked_scene, asked) = (scene.clone(), change.clone());
        let (toast_id, done, failed) = match step {
            None => (
                "write.revert",
                format!("Reverted {change}"),
                format!("{change} was not reverted"),
            ),
            Some(StepKind::Undo) => (
                "write.undo",
                format!("Undid {change}"),
                String::from("Nothing was undone"),
            ),
            Some(StepKind::Redo) => (
                "write.redo",
                format!("Redid {change}"),
                String::from("Nothing was redone"),
            ),
        };
        self.request(
            cx,
            move |client| async move {
                match step {
                    Some(kind) => client.step(&asked_scene, kind).await,
                    None => client.revert(&asked_scene, &asked).await,
                }
            },
            move |this, result, cx| {
                this.content.writing = None;
                match result {
                    Ok(reverted) => {
                        let made = reverted.change;
                        let did = match step {
                            None => "reverted",
                            Some(StepKind::Undo) => "undid",
                            Some(StepKind::Redo) => "redid",
                        };
                        log::info!("{did} {change} of {scene} as {}", made.id);
                        ui::toast::show(
                            ui::Toast::success(done)
                                .id(toast_id)
                                .description(format!("{}: {}", made.id, made.label))
                                .caption(match reverted.job {
                                    Some(_) => "The scene renders again.",
                                    None => "The scene is changed.",
                                }),
                            cx,
                        );
                    }
                    Err(error) => {
                        // The error names the operation already.
                        log::warn!("{error}");
                        let (detail, repair) = match &error {
                            ServiceError::Refused { detail, repair, .. } => {
                                (detail.clone(), repair.clone())
                            }
                            other => (other.to_string(), None),
                        };
                        let mut toast = ui::Toast::error(failed).id(toast_id).description(detail);
                        if let Some(repair) = repair {
                            toast = toast.caption(repair);
                        }
                        ui::toast::show(toast, cx);
                    }
                }
                this.read_place(&scene, cx);
                this.read_jobs(cx);
                this.read_feed(cx);
            },
        );
    }

    /// Looks for the service, and reads everything once found.
    fn discover(&mut self, cx: &mut Context<Self>) {
        self.generation += 1;
        self.feed_reading = false;
        self.content.status = Status::Starting;
        self.content.pid = None;
        let generation = self.generation;
        let Some(link) = &mut self.link else { return };
        // Ends the service owned before, if any.
        link.owned = None;
        link.client = None;
        let plan = link.plan.clone();
        let (sender, receiver) = oneshot::channel();
        link.runtime.spawn(async move {
            let _ = sender.send(service::discover(&plan, &Config::default()).await);
        });
        cx.spawn(async move |this, cx| {
            let Ok(found) = receiver.await else { return };
            let _ = this.update(cx, |this, cx| this.found(found, generation, cx));
        })
        .detach();
    }

    fn found(
        &mut self,
        found: Result<Found, ServiceError>,
        generation: u64,
        cx: &mut Context<Self>,
    ) {
        // A later search replaced this one: what it found, an owned
        // service included, is dropped and ends.
        if generation != self.generation {
            return;
        }
        match found {
            Ok(found) => {
                self.content.origin = Some(found.origin);
                self.content.address = Some(found.client.address().to_string());
                self.content.pid = found.owned.as_ref().map(OwnedService::pid);
                let background = crate::opens_in_background(
                    std::env::var(crate::BACKGROUND_VARIABLE).ok().as_deref(),
                );
                let writer = writer(std::env::var(ACTOR_VARIABLE).ok(), background, found.token);
                self.content.writes = match &writer {
                    Some(writer) => Writes::As(writer.actor.clone()),
                    None => Writes::NotBelieved,
                };
                self.content.writing = None;
                let client = match writer {
                    Some(writer) => found.client.writing_as(writer),
                    None => found.client,
                };
                if let Some(link) = &mut self.link {
                    link.client = Some(client);
                    link.owned = found.owned;
                }
                self.read_again(cx);
            }
            Err(error) => {
                self.content.origin = None;
                self.content.address = None;
                self.lose(error.to_string(), cx);
            }
        }
        cx.notify();
    }

    /// Reads everything shown again, keeping what shows until it arrives:
    /// once found, and when the service answers again.
    fn read_again(&mut self, cx: &mut Context<Self>) {
        self.read_vignettes(cx);
        self.read_verdicts(cx);
        self.read_costs(cx);
        self.read_deliverables(cx);
        self.read_project(cx);
        self.read_jobs(cx);
        self.read_feed(cx);
        let names: Vec<String> = self.content.places.keys().cloned().collect();
        for name in names {
            self.read_place(&name, cx);
        }
        // What failed while the service was away is read again on demand.
        self.content
            .images
            .retain(|_, image| image.failure().is_none());
        self.content
            .entities
            .retain(|_, entity| entity.failure().is_none());
        for place in self.content.places.values_mut() {
            place.details.retain(|_, detail| detail.failure().is_none());
        }
    }

    fn read_vignettes(&mut self, cx: &mut Context<Self>) {
        self.request(
            cx,
            |client| async move { client.vignettes().await },
            |this, result, _| keep(&mut this.content.vignettes, result.map(Arc::new)),
        );
    }

    /// Reads the verdicts on the runs and the answers on blind pairs.
    fn read_verdicts(&mut self, cx: &mut Context<Self>) {
        self.request(
            cx,
            |client| async move { client.verdicts().await },
            |this, result, _| keep(&mut this.content.verdicts, result.map(Arc::new)),
        );
        self.request(
            cx,
            |client| async move { client.pairs(None).await },
            |this, result, _| keep(&mut this.content.pairs, result.map(Arc::new)),
        );
    }

    fn read_deliverables(&mut self, cx: &mut Context<Self>) {
        self.request(
            cx,
            |client| async move { client.deliverables().await },
            |this, result, _| keep(&mut this.content.deliverables, result.map(Arc::new)),
        );
    }

    fn read_costs(&mut self, cx: &mut Context<Self>) {
        self.request(
            cx,
            |client| async move { client.costs().await },
            |this, result, _| keep(&mut this.content.costs, result.map(Arc::new)),
        );
    }

    /// Reads the project: its name and commit, its places, its engine and
    /// its styles.
    fn read_project(&mut self, cx: &mut Context<Self>) {
        self.request(
            cx,
            |client| async move { client.project().await },
            |this, result, _| keep(&mut this.content.project, result.map(Arc::new)),
        );
        self.request(
            cx,
            |client| async move { client.places().await },
            |this, result, _| keep(&mut this.content.game_places, result.map(Arc::new)),
        );
        self.request(
            cx,
            |client| async move { client.engine().await },
            |this, result, _| keep(&mut this.content.engine, result.map(Arc::new)),
        );
        self.request(
            cx,
            |client| async move { client.styles().await },
            |this, result, _| keep(&mut this.content.styles, result.map(Arc::new)),
        );
    }

    fn read_jobs(&mut self, cx: &mut Context<Self>) {
        self.request(
            cx,
            |client| async move { client.jobs().await },
            |this, result, _| keep(&mut this.content.jobs, result.map(Arc::new)),
        );
    }

    /// Reads the feed from the entry after the last one seen.
    fn read_feed(&mut self, cx: &mut Context<Self>) {
        let linked = self.link.as_ref().is_some_and(|link| link.client.is_some());
        if self.feed_reading || !linked {
            return;
        }
        self.feed_reading = true;
        let after = self.content.feed.last().map_or(0, |entry| entry.n + 1);
        self.request(
            cx,
            move |client| async move { client.activity(after).await },
            |this, result, cx| {
                this.feed_reading = false;
                match result {
                    Ok(entries) => {
                        this.content.feed_load = Load::Ready(());
                        this.take_entries(entries, cx);
                    }
                    Err(error) => keep(&mut this.content.feed_load, Err(error)),
                }
            },
        );
    }

    /// Adds new entries to the feed, and reads again what they changed.
    fn take_entries(&mut self, entries: Vec<ActivityEntry>, cx: &mut Context<Self>) {
        let next = self.content.feed.last().map_or(0, |entry| entry.n + 1);
        let fresh: Vec<ActivityEntry> = entries
            .into_iter()
            .filter(|entry| entry.n >= next)
            .collect();
        if fresh.is_empty() {
            return;
        }
        // The first read only fills the feed: everything is read anyway.
        let first = self.content.feed.is_empty();
        let mut places = HashSet::new();
        let mut verdicts = false;
        let mut styles = false;
        let mut costs = false;
        let mut deliverables = false;
        for entry in &fresh {
            styles |= entry.kind() == ActivityKind::Style;
            match entry.kind() {
                ActivityKind::Verdict | ActivityKind::Pair => verdicts = true,
                ActivityKind::Cost => costs = true,
                ActivityKind::Deliver | ActivityKind::DeliverableVerdict => deliverables = true,
                ActivityKind::Captures | ActivityKind::Cross | ActivityKind::Try => {}
                ActivityKind::Other => {}
                _ => {
                    if let Some(name) = &entry.name {
                        places.insert(name.clone());
                    }
                }
            }
        }
        self.content.forget_rendered_runs(&fresh);
        let mut feed = self.content.feed.as_ref().clone();
        feed.extend(fresh);
        self.content.feed = Arc::new(feed);
        if first {
            return;
        }
        if !places.is_empty() {
            self.read_vignettes(cx);
        }
        for name in places {
            if self.content.places.contains_key(&name) {
                self.read_place(&name, cx);
            }
        }
        if verdicts {
            self.read_verdicts(cx);
        }
        if costs {
            self.read_costs(cx);
        }
        if deliverables {
            self.read_deliverables(cx);
        }
        // A style written into a place changes the place's style.
        if styles {
            self.read_project(cx);
        }
    }

    /// Reads a place's runs, scene and changes, keeping what shows.
    fn read_place(&mut self, name: &str, cx: &mut Context<Self>) {
        let recipe = self
            .content
            .vignette(name)
            .is_some_and(|vignette| !vignette.is_scene());
        let wanted = name.to_string();
        let owner = name.to_string();
        self.request(
            cx,
            move |client| async move { client.runs(&wanted).await },
            move |this, result, _| {
                if let Some(place) = this.content.places.get_mut(&owner) {
                    keep(&mut place.runs, result.map(Arc::new));
                }
            },
        );
        if recipe {
            if let Some(place) = self.content.places.get_mut(name) {
                place.scene = Load::Ready(None);
                place.history = Load::Ready(Arc::default());
            }
            return;
        }
        let wanted = name.to_string();
        let owner = name.to_string();
        self.request(
            cx,
            move |client| async move {
                let scene = client.scene(&wanted).await?;
                let history = match scene {
                    Some(_) => client.history(&wanted).await?,
                    None => Vec::new(),
                };
                Ok((scene, history))
            },
            move |this, result, _| {
                // A scene at a new revision drops the entities read before.
                let before = this
                    .content
                    .places
                    .get(&owner)
                    .and_then(|place| place.scene.ready().cloned().flatten())
                    .map(|scene| scene.rev.clone());
                let after = match &result {
                    Ok((Some(scene), _)) => Some(scene.rev.clone()),
                    _ => before.clone(),
                };
                if before != after {
                    this.content.entities.retain(|key, _| key.scene != owner);
                }
                if let Some(place) = this.content.places.get_mut(&owner) {
                    let (scene, history) = match result {
                        Ok((scene, history)) => (Ok(scene.map(Arc::new)), Ok(Arc::new(history))),
                        Err(error) => (Err(error.clone()), Err(error)),
                    };
                    keep(&mut place.scene, scene);
                    keep(&mut place.history, history);
                }
            },
        );
    }

    fn start_ticks(&mut self, cx: &mut Context<Self>) {
        self._ticks = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                    return;
                }
            }
        }));
    }

    /// Reads the feed while the service answers, and probes it while it
    /// does not; notices an owned service that stopped.
    fn tick(&mut self, cx: &mut Context<Self>) {
        let ended = self
            .link
            .as_mut()
            .and_then(|link| link.owned.as_mut())
            .is_some_and(OwnedService::has_ended);
        if ended {
            let lines = self
                .link
                .as_mut()
                .and_then(|link| {
                    link.client = None;
                    link.owned.take()
                })
                .map(|owned| owned.last_lines())
                .unwrap_or_default();
            self.content.pid = None;
            let last = lines
                .last()
                .map(|line| format!(": {line}"))
                .unwrap_or_default();
            self.lose(
                format!("the service the application started has stopped{last}"),
                cx,
            );
            return;
        }
        match self.content.status {
            Status::Live => {
                self.read_feed(cx);
                self.read_jobs(cx);
            }
            Status::Unreachable { .. } => self.read_vignettes(cx),
            Status::Starting => {}
        }
    }
}

/// An answer to a first read.
fn fresh<T>(result: Result<T, ServiceError>) -> Load<T> {
    match result {
        Ok(value) => Load::Ready(value),
        Err(error) => Load::Failed(error.to_string()),
    }
}

/// Takes a new answer, keeping a ready value when a read again fails.
fn keep<T>(load: &mut Load<T>, result: Result<T, ServiceError>) {
    match result {
        Ok(value) => *load = Load::Ready(value),
        Err(error) if load.ready().is_none() => *load = Load::Failed(error.to_string()),
        Err(_) => {}
    }
}
