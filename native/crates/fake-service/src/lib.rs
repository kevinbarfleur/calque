//! A local stand-in for the Levelsmith core's service, for tests.
//!
//! The fake answers the read-only routes the `service` crate's client uses,
//! from answers recorded on the real service (`recordings/`, listed in
//! `recordings/index.json`: each route's path, status and file). It listens
//! on 127.0.0.1 only, on a port of its own, never on the service's 47830.
//!
//! - A recorded route answers its recorded status and body, byte for byte.
//! - `GET /api/activity?after=<n>` answers the recorded feed's entries from
//!   `n` on, at most the last 200, as the core does.
//! - `GET /img/<name>/<run>/<file>` answers a small generated PNG for every
//!   image a recorded run lists: the real renders are not recorded. Each
//!   image has its own colour, so two images never look the same.
//! - `POST /api/scenes/<name>/revert` reverts a recorded change as the core
//!   would, without changing the recordings ([`FakeService::written`] lists
//!   what was accepted; [`FakeService::set_joueur_token`] lets a write say
//!   `joueur`, as the binary does with `LEVELSMITH_JOUEUR_TOKEN`).
//! - `POST /api/scenes/<name>/undo` and `/redo` revert the change [`steps`]
//!   finds on the recorded history, as the core's `scene.step`; a recorded
//!   Outliner without `undo` and `redo` (recorded before the core served
//!   them) is answered with them, found the same way.
//! - `GET /deliverable-img/<id>/<file>` answers a generated PNG for every
//!   image a recorded deliverable lists (its stations' before and after, its
//!   board); `POST /api/deliverables/<id>/verdict` takes a verdict as the
//!   core does (`livrables.judge`), and `GET /api/deliverables` serves the
//!   recorded list with the person's accepted verdicts applied.
//! - `POST /api/verdict` takes a verdict on a run as the core does
//!   (`noyau.verdict`), and `GET /api/verdicts[?name=]` serves the recorded
//!   verdicts with those accepted since after them.
//! - `GET /api/pair/next[?name=]` draws a blind pair from the recorded
//!   runs' images as the core does (`noyau.next_pair`): the same view of a
//!   study under two runs or lights. The fake draws in a fixed order and
//!   skips the pairs answered, so the next pair differs; `null` once none
//!   is left. `POST /api/pair` takes an answer as the core does
//!   (`noyau.pair`), and `GET /api/pairs[?name=]` lists those accepted.
//! - `POST /api/scenes/<scene>/style` gives a recorded scene a recorded
//!   style as the core does, with its refusals (`EXPECT_REQUIS`,
//!   `REVISION_PERIMEE`, `STYLE_INCONNU`).
//! - `POST /api/render` queues a render as the core does
//!   (`noyau.submit_render`), and `GET /api/jobs` serves the recorded queue
//!   with those queued since, still waiting: the fake renders nothing.
//! - Anything else answers 404 `{"error": "unknown endpoint"}`, the core's
//!   answer, and other writes answer 405.
//! - [`FakeService::fail_with`] makes every route answer a failure status,
//!   to test how the client and the window take it.
//!
//! ```no_run
//! # async fn example() -> std::io::Result<()> {
//! let fake = fake_service::FakeService::start(fake_service::Recordings::built_in()?, 0).await?;
//! println!("{}", fake.url());
//! # Ok(())
//! # }
//! ```

use bytes::Bytes;
use http_body_util::{BodyExt as _, Full};
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::convert::Infallible;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

/// The feed's route.
const ACTIVITY: &str = "/api/activity";
/// The route the feed was recorded from.
const ACTIVITY_RECORDED: &str = "/api/activity?after=0";
/// How many entries one read of the feed returns at most, as the core.
const ACTIVITY_LIMIT: usize = 200;
/// The size of a generated image: the renders' 16:9, small.
const IMAGE_SIZE: (u32, u32) = (64, 36);
/// The deliverables' route.
const DELIVERABLES: &str = "/api/deliverables";
/// The verdicts on runs: given, and listed.
const VERDICT: &str = "/api/verdict";
const VERDICTS: &str = "/api/verdicts";
/// The blind pairs: drawn, answered, and listed.
const PAIR_NEXT: &str = "/api/pair/next";
const PAIR: &str = "/api/pair";
const PAIRS: &str = "/api/pairs";
/// The render queue: a render queued, and the queue read.
const RENDER: &str = "/api/render";
const JOBS: &str = "/api/jobs";

/// One entry of `index.json`.
#[derive(Deserialize)]
struct Entry {
    path: String,
    status: u16,
    file: String,
}

/// A recorded answer.
#[derive(Clone)]
struct Answer {
    status: u16,
    body: Bytes,
}

/// What the fake serves.
#[derive(Clone)]
pub struct Recordings {
    routes: HashMap<String, Answer>,
    feed: Vec<Value>,
    images: BTreeSet<(String, String, String)>,
    /// The deliverables' images, as `(id, file)`.
    deliverable_images: BTreeSet<(String, String)>,
}

impl Recordings {
    /// The recordings that come with the crate.
    pub fn directory() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("recordings")
    }

    /// The recordings that come with the crate, loaded.
    pub fn built_in() -> io::Result<Self> {
        Self::load(&Self::directory())
    }

    /// Loads the recordings in `directory`, listed by its `index.json`.
    pub fn load(directory: &Path) -> io::Result<Self> {
        let index: Vec<Entry> =
            serde_json::from_slice(&std::fs::read(directory.join("index.json"))?)
                .map_err(io::Error::other)?;
        let mut routes = HashMap::new();
        for entry in index {
            let body = std::fs::read(directory.join(&entry.file))?;
            routes.insert(
                entry.path,
                Answer {
                    status: entry.status,
                    body: Bytes::from(body),
                },
            );
        }
        let feed = match routes.get(ACTIVITY_RECORDED) {
            Some(answer) => serde_json::from_slice(&answer.body).map_err(io::Error::other)?,
            None => Vec::new(),
        };
        let mut images = BTreeSet::new();
        for answer in routes.values().filter(|answer| answer.status == 200) {
            collect_images(
                &serde_json::from_slice(&answer.body).unwrap_or(Value::Null),
                &mut images,
            );
        }
        let deliverable_images = routes
            .get(DELIVERABLES)
            .map(|answer| deliverable_images(&answer.body))
            .unwrap_or_default();
        Ok(Self {
            routes,
            feed,
            images,
            deliverable_images,
        })
    }

    /// The recorded body of `path`, such as `/api/vignettes`.
    pub fn body(&self, path: &str) -> Option<&[u8]> {
        self.routes.get(path).map(|answer| answer.body.as_ref())
    }

    /// The body the fake serves on `path` (no query), recorded as it is or
    /// completed as the fake completes it: a scene's Outliner with its
    /// `undo` and `redo`.
    pub fn served(&self, path: &str) -> Option<Bytes> {
        self.routes.get(path)?;
        Some(self.answer(path, None).body)
    }

    /// Every recorded path.
    pub fn paths(&self) -> Vec<&str> {
        let mut paths: Vec<&str> = self.routes.keys().map(String::as_str).collect();
        paths.sort_unstable();
        paths
    }

    /// The images the fake serves, as `(name, run, file)`.
    pub fn images(&self) -> impl Iterator<Item = (&str, &str, &str)> {
        self.images
            .iter()
            .map(|(name, run, file)| (name.as_str(), run.as_str(), file.as_str()))
    }

    fn answer(&self, path: &str, query: Option<&str>) -> Answer {
        if path == ACTIVITY {
            return self.activity(query);
        }
        if let Some(rest) = path.strip_prefix("/img/") {
            let parts: Vec<&str> = rest.split('/').collect();
            if let [name, run, file] = parts[..]
                && self
                    .images
                    .contains(&(name.to_string(), run.to_string(), file.to_string()))
            {
                return Answer {
                    status: 200,
                    body: Bytes::from(image(file)),
                };
            }
            return not_found("not found: image");
        }
        if let Some(rest) = path.strip_prefix("/deliverable-img/") {
            if let Some((id, file)) = rest.split_once('/')
                && self
                    .deliverable_images
                    .contains(&(id.to_string(), file.to_string()))
            {
                return Answer {
                    status: 200,
                    body: Bytes::from(image(file)),
                };
            }
            return not_found("not found: deliverable image");
        }
        if query.is_none()
            && let Some(scene) = path
                .strip_prefix("/api/scenes/")
                .filter(|scene| !scene.contains('/'))
            && let Some(answer) = self.routes.get(path).filter(|answer| answer.status == 200)
        {
            return self.with_steps(scene, answer);
        }
        let key = match query {
            Some(query) => format!("{path}?{query}"),
            None => path.to_string(),
        };
        self.routes
            .get(&key)
            .cloned()
            .unwrap_or_else(|| not_found("unknown endpoint"))
    }

    /// A recorded Outliner with its `undo` and `redo`, which the core serves
    /// since 18 December 2026: found by [`steps`] on the recorded history
    /// when the recording predates them.
    fn with_steps(&self, scene: &str, answer: &Answer) -> Answer {
        let Ok(Value::Object(mut outliner)) = serde_json::from_slice::<Value>(&answer.body) else {
            return answer.clone();
        };
        if outliner.contains_key("undo") {
            return answer.clone();
        }
        let history: Vec<Value> = self
            .body(&format!("/api/scenes/{scene}/history"))
            .and_then(|body| serde_json::from_slice(body).ok())
            .unwrap_or_default();
        let (undo, redo) = steps(&history);
        outliner.insert("undo".into(), step_summary(undo));
        outliner.insert("redo".into(), step_summary(redo));
        Answer {
            status: answer.status,
            body: Bytes::from(serde_json::to_vec(&outliner).unwrap_or_default()),
        }
    }

    /// The feed from `after` on, at most its last [`ACTIVITY_LIMIT`] entries.
    fn activity(&self, query: Option<&str>) -> Answer {
        let after = query
            .into_iter()
            .flat_map(|query| query.split('&'))
            .find_map(|pair| pair.strip_prefix("after="))
            .map_or(Some(0), |value| value.parse::<u64>().ok());
        let Some(after) = after else {
            return Answer {
                status: 500,
                body: json_error("invalid literal for int()"),
            };
        };
        let entries: Vec<&Value> = self
            .feed
            .iter()
            .filter(|entry| entry["n"].as_u64().is_some_and(|n| n >= after))
            .collect();
        let start = entries.len().saturating_sub(ACTIVITY_LIMIT);
        Answer {
            status: 200,
            body: Bytes::from(serde_json::to_vec(&entries[start..]).unwrap_or_default()),
        }
    }
}

/// The images a recorded answer lists: a run's (its `name`, `run` and
/// `images`), wherever it appears.
fn collect_images(value: &Value, images: &mut BTreeSet<(String, String, String)>) {
    match value {
        Value::Array(items) => items.iter().for_each(|item| collect_images(item, images)),
        Value::Object(fields) => {
            if let (Some(name), Some(run), Some(Value::Array(files))) = (
                fields.get("name").and_then(Value::as_str),
                fields.get("run").and_then(Value::as_str),
                fields.get("images"),
            ) {
                for file in files.iter().filter_map(Value::as_str) {
                    images.insert((name.to_string(), run.to_string(), file.to_string()));
                }
            }
            fields
                .values()
                .for_each(|field| collect_images(field, images));
        }
        _ => {}
    }
}

/// The images the recorded deliverables list: each station's before and
/// after, and the board.
fn deliverable_images(body: &[u8]) -> BTreeSet<(String, String)> {
    let listed: Vec<Value> = serde_json::from_slice(body).unwrap_or_default();
    let mut images = BTreeSet::new();
    for deliverable in &listed {
        let Some(id) = deliverable["id"].as_str() else {
            continue;
        };
        let stations = deliverable["stations"].as_array().into_iter().flatten();
        let files = stations
            .flat_map(|station| [&station["before"], &station["after"]])
            .chain([&deliverable["board"]])
            .filter_map(Value::as_str);
        for file in files {
            images.insert((id.to_string(), file.to_string()));
        }
    }
    images
}

/// The deliverable states the core gives a person's choice.
fn deliverable_state(choice: &str) -> &'static str {
    match choice {
        "garder" => "kept",
        "reprendre" => "rework",
        _ => "rejected",
    }
}

/// A render queued as the core answers it (`noyau.submit_render`): the
/// `n`th write, waiting.
fn job_record(n: usize, body: &Value) -> Value {
    serde_json::json!({
        "id": format!("j{n}"),
        "name": body["name"],
        "state": "attente",
        "t": "2026-12-18T09:00:00",
        "actor": body["actor"].as_str().unwrap_or("inconnu"),
    })
}

/// A verdict on a run as the core records it (`noyau.verdict`).
fn verdict_record(body: &Value) -> Value {
    serde_json::json!({
        "t": "2026-12-18T09:00:00",
        "actor": body["actor"].as_str().unwrap_or("inconnu"),
        "name": body["name"],
        "run": body["run"],
        "variant": body["variant"],
        "view": body["view"],
        "choice": body["choice"],
        "note": body["note"].as_str().unwrap_or_default(),
    })
}

/// One image of a study's view: its run, its light and its file.
type Shot = (String, String, String);

/// An answer on a blind pair as the core records it (`noyau.pair`).
fn pair_record(body: &Value) -> Value {
    serde_json::json!({
        "t": "2026-12-18T09:00:00",
        "actor": body["actor"].as_str().unwrap_or("inconnu"),
        "left": body["left"],
        "right": body["right"],
        "winner": body["winner"],
        "note": body["note"].as_str().unwrap_or_default(),
    })
}

/// A pair whichever side each image stands on: its two sides' study, run,
/// light and view, in order.
fn pair_key(left: &Value, right: &Value) -> (String, String) {
    let side = |side: &Value| {
        ["name", "run", "variant", "view"]
            .map(|key| side[key].as_str().unwrap_or_default())
            .join("/")
    };
    let (left, right) = (side(left), side(right));
    if left <= right {
        (left, right)
    } else {
        (right, left)
    }
}

/// The value of `key` in a query, its `%XX` and `+` decoded.
fn query_value(query: Option<&str>, key: &str) -> Option<String> {
    let value = query?
        .split('&')
        .find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))?;
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escaped = (bytes[index] == b'%')
            .then(|| value.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (bytes[index], escaped) {
            (_, Some(byte)) => {
                decoded.push(byte);
                index += 3;
            }
            (b'+', None) => {
                decoded.push(b' ');
                index += 1;
            }
            (byte, None) => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    Some(String::from_utf8_lossy(&decoded).into_owned())
}

fn json_error(text: &str) -> Bytes {
    Bytes::from(serde_json::to_vec(&serde_json::json!({ "error": text })).unwrap_or_default())
}

fn not_found(text: &str) -> Answer {
    Answer {
        status: 404,
        body: json_error(text),
    }
}

/// A plain image whose colour comes from its file's name.
pub fn image(file: &str) -> Vec<u8> {
    let hash = file.bytes().fold(2_166_136_261_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    });
    let [red, green, blue, _] = hash.to_le_bytes();
    let (width, height) = IMAGE_SIZE;
    let pixels: Vec<u8> = (0..width * height)
        .flat_map(|_| [red, green, blue])
        .collect();
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("an image in memory");
        writer
            .write_image_data(&pixels)
            .expect("an image in memory");
    }
    bytes
}

/// A write the fake accepted.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    /// The route, such as `/api/scenes/v06/revert`.
    pub path: String,
    /// The body, its `actor` included.
    pub body: Value,
}

/// What the running fake shares with its connections.
struct Shared {
    recordings: Recordings,
    /// Every request, as `METHOD path?query`.
    requests: Mutex<Vec<String>>,
    /// A status every route answers instead, or 0.
    failure: AtomicU16,
    /// The token that lets a write say `joueur`, as the core's.
    joueur_token: Mutex<Option<String>>,
    /// The writes accepted, in order.
    written: Mutex<Vec<Written>>,
}

impl Shared {
    /// Whether `actor` may write: `joueur` only with the token.
    fn believed(&self, actor: &str, joueur: Option<&str>) -> bool {
        let token = self
            .joueur_token
            .lock()
            .ok()
            .and_then(|token| token.clone());
        actor != "joueur" || (token.is_some() && joueur == token.as_deref())
    }

    /// `POST /api/deliverables/<id>/verdict`, as the core answers it
    /// (`livrables.judge`): `joueur` only with the token (403), a recorded
    /// deliverable (404 `UNKNOWN_DELIVERABLE`), a choice among `garder`,
    /// `reprendre` and `rejeter` (400 `BAD_CHOICE`); the verdict otherwise.
    fn judge(&self, path: &str, id: &str, body: &Value, joueur: Option<&str>) -> Answer {
        let actor = body["actor"].as_str().unwrap_or("inconnu");
        if !self.believed(actor, joueur) {
            return Answer {
                status: 403,
                body: json_error("seule la page de l'Atelier peut parler au nom du joueur"),
            };
        }
        let known = self
            .recordings
            .body(DELIVERABLES)
            .and_then(|body| serde_json::from_slice::<Vec<Value>>(body).ok())
            .unwrap_or_default();
        let Some(deliverable) = known.iter().find(|deliverable| deliverable["id"] == id) else {
            return refusal(
                404,
                "UNKNOWN_DELIVERABLE",
                &format!("no deliverable is named {id}"),
                "levelsmith.py deliverables lists them",
            );
        };
        let choice = body["choice"].as_str().unwrap_or_default();
        if !matches!(choice, "garder" | "reprendre" | "rejeter") {
            return refusal(
                400,
                "BAD_CHOICE",
                "choice must be one of ('garder', 'reprendre', 'rejeter')",
                "garder, reprendre or rejeter",
            );
        }
        let Ok(mut written) = self.written.lock() else {
            return Answer {
                status: 500,
                body: json_error("the fake's lock is poisoned"),
            };
        };
        written.push(Written {
            path: path.to_string(),
            body: body.clone(),
        });
        let verdict = serde_json::json!({
            "t": "2026-12-18T09:00:00", "actor": actor, "deliverable": id,
            "place": deliverable["place"], "choice": choice,
            "note": body["note"].as_str().unwrap_or_default(),
        });
        Answer {
            status: 200,
            body: Bytes::from(serde_json::to_vec(&verdict).unwrap_or_default()),
        }
    }

    /// `GET /api/deliverables`: the recorded list, the verdicts accepted
    /// since applied as the core applies them (the person's latest sets
    /// `verdict` and `state`, an agent's joins `other_verdicts`).
    fn deliverables(&self) -> Answer {
        let Some(body) = self.recordings.body(DELIVERABLES) else {
            return not_found("unknown endpoint");
        };
        let Ok(mut listed) = serde_json::from_slice::<Vec<Value>>(body) else {
            return Answer {
                status: 200,
                body: Bytes::copy_from_slice(body),
            };
        };
        let written = self.written();
        for write in written
            .iter()
            .filter(|write| write.path.ends_with("/verdict"))
        {
            let id = write
                .path
                .trim_start_matches("/api/deliverables/")
                .trim_end_matches("/verdict");
            let Some(deliverable) = listed.iter_mut().find(|d| d["id"] == id) else {
                continue;
            };
            let actor = write.body["actor"].as_str().unwrap_or("inconnu");
            let choice = write.body["choice"].as_str().unwrap_or_default();
            let verdict = serde_json::json!({
                "t": "2026-12-18T09:00:00", "actor": actor, "deliverable": id,
                "place": deliverable["place"], "choice": choice,
                "note": write.body["note"].as_str().unwrap_or_default(),
            });
            if actor == "joueur" {
                deliverable["state"] = Value::from(deliverable_state(choice));
                deliverable["verdict"] = verdict;
            } else if let Some(others) = deliverable["other_verdicts"].as_array_mut() {
                others.push(verdict);
            } else {
                deliverable["other_verdicts"] = Value::Array(vec![verdict]);
            }
        }
        Answer {
            status: 200,
            body: Bytes::from(serde_json::to_vec(&listed).unwrap_or_default()),
        }
    }

    /// `POST /api/verdict`, as the core answers it (`noyau.verdict`):
    /// `joueur` only with the token (403), a `name` and a `run` (400, the
    /// core's `KeyError`), a choice among `garder`, `reprendre` and
    /// `rejeter` (400); the record otherwise.
    fn give_verdict(&self, path: &str, body: &Value, joueur: Option<&str>) -> Answer {
        let actor = body["actor"].as_str().unwrap_or("inconnu");
        if !self.believed(actor, joueur) {
            return Answer {
                status: 403,
                body: json_error("seule la page de l'Atelier peut parler au nom du joueur"),
            };
        }
        for key in ["name", "run"] {
            if body[key].as_str().is_none() {
                return Answer {
                    status: 400,
                    body: json_error(&format!("'{key}'")),
                };
            }
        }
        let choice = body["choice"].as_str().unwrap_or_default();
        if !matches!(choice, "garder" | "reprendre" | "rejeter") {
            return Answer {
                status: 400,
                body: json_error("choice must be one of ('garder', 'reprendre', 'rejeter')"),
            };
        }
        let record = verdict_record(body);
        let Ok(mut written) = self.written.lock() else {
            return Answer {
                status: 500,
                body: json_error("the fake's lock is poisoned"),
            };
        };
        written.push(Written {
            path: path.to_string(),
            body: body.clone(),
        });
        Answer {
            status: 200,
            body: Bytes::from(serde_json::to_vec(&record).unwrap_or_default()),
        }
    }

    /// `POST /api/render`: a job waiting, under the caller's name, as the
    /// core answers it (`noyau.submit_render`); 400 without a `name`.
    fn render(&self, path: &str, body: &Value, joueur: Option<&str>) -> Answer {
        let actor = body["actor"].as_str().unwrap_or("inconnu");
        if !self.believed(actor, joueur) {
            return Answer {
                status: 403,
                body: json_error("seule la page de l'Atelier peut parler au nom du joueur"),
            };
        }
        if body["name"].as_str().is_none() {
            return Answer {
                status: 400,
                body: json_error("'name'"),
            };
        }
        let Ok(mut written) = self.written.lock() else {
            return Answer {
                status: 500,
                body: json_error("the fake's lock is poisoned"),
            };
        };
        written.push(Written {
            path: path.to_string(),
            body: body.clone(),
        });
        let job = job_record(written.len(), body);
        Answer {
            status: 200,
            body: Bytes::from(serde_json::to_vec(&job).unwrap_or_default()),
        }
    }

    /// `GET /api/jobs`: the recorded queue, then the renders queued since,
    /// still waiting: those asked for, and those a write on a scene (a
    /// revert, an Undo, a Redo, a style) queued after it.
    fn jobs(&self) -> Answer {
        let mut jobs: Vec<Value> = self
            .recordings
            .body(JOBS)
            .and_then(|body| serde_json::from_slice(body).ok())
            .unwrap_or_default();
        jobs.extend(
            self.written()
                .iter()
                .enumerate()
                .filter_map(|(index, write)| {
                    if write.path == RENDER {
                        return Some(job_record(index + 1, &write.body));
                    }
                    let (scene, action) =
                        write.path.strip_prefix("/api/scenes/")?.split_once('/')?;
                    // A change asked not to render queues nothing.
                    let renders = !(action == "change" && write.body["render"] == false);
                    (matches!(action, "revert" | "undo" | "redo" | "style" | "change") && renders)
                        .then(|| {
                            let mut body = write.body.clone();
                            body["name"] = Value::from(scene);
                            job_record(index + 1, &body)
                        })
                }),
        );
        Answer {
            status: 200,
            body: Bytes::from(serde_json::to_vec(&jobs).unwrap_or_default()),
        }
    }

    /// `GET /api/verdicts[?name=]`: the recorded verdicts, then those
    /// accepted since, oldest first, as the core's file reads.
    fn verdicts(&self, query: Option<&str>) -> Answer {
        let path = match query {
            Some(query) => format!("{VERDICTS}?{query}"),
            None => VERDICTS.to_string(),
        };
        let mut listed: Vec<Value> = self
            .recordings
            .body(&path)
            .or_else(|| self.recordings.body(VERDICTS))
            .and_then(|body| serde_json::from_slice(body).ok())
            .unwrap_or_default();
        let name = query
            .and_then(|query| query.strip_prefix("name="))
            .map(str::to_string);
        if let Some(name) = &name {
            listed.retain(|verdict| verdict["name"] == name.as_str());
        }
        for write in self.written().iter().filter(|write| write.path == VERDICT) {
            let record = verdict_record(&write.body);
            if name
                .as_ref()
                .is_none_or(|name| record["name"] == name.as_str())
            {
                listed.push(record);
            }
        }
        Answer {
            status: 200,
            body: Bytes::from(serde_json::to_vec(&listed).unwrap_or_default()),
        }
    }

    /// `GET /api/pair/next[?name=]`: the first pair of images of one view
    /// of a study, under two runs or lights, not answered yet; newest runs
    /// first. `null` once there is none, as the core answers.
    fn next_pair(&self, query: Option<&str>) -> Answer {
        let name = query_value(query, "name");
        let answered: BTreeSet<(String, String)> = self
            .written()
            .iter()
            .filter(|write| write.path == PAIR)
            .map(|write| pair_key(&write.body["left"], &write.body["right"]))
            .collect();
        // (study, view) -> its images as (run, light, file).
        let mut views: BTreeMap<(String, String), Vec<Shot>> = BTreeMap::new();
        for (study, run, file) in self.recordings.images() {
            if name.as_deref().is_some_and(|name| name != study) {
                continue;
            }
            let Some((light, view)) = file
                .strip_suffix(".png")
                .and_then(|stem| stem.split_once("__"))
            else {
                continue;
            };
            views
                .entry((study.to_string(), view.to_string()))
                .or_default()
                .push((run.to_string(), light.to_string(), file.to_string()));
        }
        for ((study, view), mut images) in views {
            // The newest run first, as the core draws from the last three.
            images.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            let side = |(run, light, file): &Shot| {
                serde_json::json!({
                    "name": study, "run": run, "variant": light, "view": view, "file": file,
                })
            };
            for (index, left) in images.iter().enumerate() {
                for right in &images[index + 1..] {
                    let (left, right) = (side(left), side(right));
                    if !answered.contains(&pair_key(&left, &right)) {
                        let pair = serde_json::json!({ "left": left, "right": right });
                        return Answer {
                            status: 200,
                            body: Bytes::from(serde_json::to_vec(&pair).unwrap_or_default()),
                        };
                    }
                }
            }
        }
        Answer {
            status: 200,
            body: Bytes::from_static(b"null"),
        }
    }

    /// `POST /api/pair`, as the core answers it (`noyau.pair`): `joueur`
    /// only with the token (403), a `left` and a `right` (400, the core's
    /// `KeyError`), a winner among `left`, `right` and `equal` (400); the
    /// record otherwise.
    fn answer_pair(&self, path: &str, body: &Value, joueur: Option<&str>) -> Answer {
        let actor = body["actor"].as_str().unwrap_or("inconnu");
        if !self.believed(actor, joueur) {
            return Answer {
                status: 403,
                body: json_error("seule la page de l'Atelier peut parler au nom du joueur"),
            };
        }
        for key in ["left", "right"] {
            if !body[key].is_object() {
                return Answer {
                    status: 400,
                    body: json_error(&format!("'{key}'")),
                };
            }
        }
        if !matches!(body["winner"].as_str(), Some("left" | "right" | "equal")) {
            return Answer {
                status: 400,
                body: json_error("winner must be left, right or equal"),
            };
        }
        let Ok(mut written) = self.written.lock() else {
            return Answer {
                status: 500,
                body: json_error("the fake's lock is poisoned"),
            };
        };
        written.push(Written {
            path: path.to_string(),
            body: body.clone(),
        });
        Answer {
            status: 200,
            body: Bytes::from(serde_json::to_vec(&pair_record(body)).unwrap_or_default()),
        }
    }

    /// `GET /api/pairs[?name=]`: the answers accepted, oldest first.
    fn pairs(&self, query: Option<&str>) -> Answer {
        let name = query_value(query, "name");
        let listed: Vec<Value> = self
            .written()
            .iter()
            .filter(|write| write.path == PAIR)
            .map(|write| pair_record(&write.body))
            .filter(|record| {
                name.as_ref()
                    .is_none_or(|name| record["left"]["name"] == name.as_str())
            })
            .collect();
        Answer {
            status: 200,
            body: Bytes::from(serde_json::to_vec(&listed).unwrap_or_default()),
        }
    }

    fn written(&self) -> Vec<Written> {
        self.written
            .lock()
            .map(|written| written.clone())
            .unwrap_or_default()
    }

    /// `POST /api/scenes/<scene>/revert`, as the core answers it
    /// (`scene.py`, `_revert`) on the recorded history, which the fake never
    /// changes:
    ///
    /// - `joueur` only with the token (403);
    /// - a change by its id, or a revision meaning its latest change; none
    ///   is `CHANGEMENT_INCONNU` (400);
    /// - refused as `REVERT_CONFLIT` (409) when a later change touched what
    ///   this one changed: the same field of an entity, an entity it added
    ///   or removed, or the same key of the scene. The core compares the
    ///   scene's current values; on a history replayed in order, the two
    ///   agree;
    /// - otherwise the new change, `c<n>` after the recorded ones and the
    ///   reverts already accepted, and a queued render.
    fn revert(&self, path: &str, scene: &str, body: &Value, joueur: Option<&str>) -> Answer {
        self.revert_change(path, scene, None, body, joueur)
    }

    /// `POST /api/scenes/<scene>/undo` or `/redo`, as the core answers it
    /// (`scene.py`, `step`): the change [`steps`] finds on the recorded
    /// history, reverted as [`Shared::revert`] does, or `RIEN_A_ANNULER` /
    /// `RIEN_A_REFAIRE` (400) when there is none.
    fn step(
        &self,
        path: &str,
        scene: &str,
        redo: bool,
        body: &Value,
        joueur: Option<&str>,
    ) -> Answer {
        let Some(history) = self.history(scene) else {
            return not_found("not a data scene");
        };
        let (undo, redone) = steps(&history);
        let target = if redo { redone } else { undo };
        let Some(id) = target.and_then(|change| change["id"].as_str()) else {
            let (code, verb, repair) = if redo {
                (
                    "RIEN_A_REFAIRE",
                    "rétablir",
                    "lire l'historique : levelsmith.py history <nom>",
                )
            } else {
                (
                    "RIEN_A_ANNULER",
                    "annuler",
                    "lire l'historique : levelsmith.py history <nom>",
                )
            };
            return refusal(400, code, &format!("{scene} n'a rien à {verb}"), repair);
        };
        let id = id.to_string();
        self.revert_change(path, scene, Some(&id), body, joueur)
    }

    /// `POST /api/scenes/<scene>/style`, as the core answers it
    /// (`serveur.py`, `scene.change`): the person's name only with the token,
    /// an agent's write only with the revision it read (`EXPECT_REQUIS`),
    /// refused when the recorded scene is at another (`REVISION_PERIMEE`,
    /// 409) or the style is not recorded (`STYLE_INCONNU`); otherwise the
    /// named change, no place written, and a render waiting.
    fn style(&self, path: &str, scene: &str, body: &Value, joueur: Option<&str>) -> Answer {
        let actor = body["actor"].as_str().unwrap_or("inconnu");
        if !self.believed(actor, joueur) {
            return Answer {
                status: 403,
                body: json_error("seule la page de l'Atelier peut parler au nom du joueur"),
            };
        }
        let Some(history) = self.history(scene) else {
            return not_found("not a data scene");
        };
        let Some(style) = body["style"].as_str() else {
            return Answer {
                status: 400,
                body: json_error("'style'"),
            };
        };
        if let Some(refused) = self.unexpected(scene, actor, body) {
            return refused;
        }
        let known: Vec<Value> = self
            .recordings
            .body("/api/styles")
            .and_then(|body| serde_json::from_slice(body).ok())
            .unwrap_or_default();
        if style != "jeu" && !known.iter().any(|known| known["name"] == style) {
            return refusal(
                400,
                "STYLE_INCONNU",
                &format!("aucun style {style}"),
                "levelsmith.py styles",
            );
        }
        let Ok(mut written) = self.written.lock() else {
            return Answer {
                status: 500,
                body: json_error("the fake's lock is poisoned"),
            };
        };
        written.push(Written {
            path: path.to_string(),
            body: body.clone(),
        });
        let n = history.len() + written.len();
        let answer = serde_json::json!({
            "change": { "id": format!("c{n}"), "rev": format!("rev_fake{n:04}"),
                        "label": format!("le style « {style} »") },
            "written": [],
            "job": { "id": format!("fake-{n}"), "name": scene, "state": "attente", "actor": actor },
        });
        Answer {
            status: 200,
            body: Bytes::from(serde_json::to_vec(&answer).unwrap_or_default()),
        }
    }

    /// An agent's write without the revision it read (`EXPECT_REQUIS`), or
    /// from another revision than the recorded scene's
    /// (`REVISION_PERIMEE`, 409), as the core refuses them; the person may
    /// write without one.
    fn unexpected(&self, scene: &str, actor: &str, body: &Value) -> Option<Answer> {
        let expect = body["expect"].as_str().filter(|rev| !rev.is_empty());
        if expect.is_none() && actor != "joueur" {
            return Some(refusal(
                400,
                "EXPECT_REQUIS",
                "un agent doit dire quelle révision il a lue",
                "Ajouter --expect <révision> (levelsmith.py scene <nom>).",
            ));
        }
        let rev = self
            .outliner(scene)
            .and_then(|outliner| outliner["rev"].as_str().map(str::to_string))
            .unwrap_or_default();
        let expect = expect?;
        (expect != rev).then(|| {
            refusal(
                409,
                "REVISION_PERIMEE",
                &format!("la scène est à {rev}, le changement partait de {expect}"),
                "relire la scène (levelsmith.py scene <nom>) puis refaire le changement sur la \
                 révision actuelle",
            )
        })
    }

    /// The recorded Outliner of `scene`.
    fn outliner(&self, scene: &str) -> Option<Value> {
        self.recordings
            .body(&format!("/api/scenes/{scene}"))
            .and_then(|body| serde_json::from_slice::<Value>(body).ok())
    }

    /// `POST /api/scenes/<scene>/change`, as the core answers it
    /// (`serveur.py`, `scene.change`): the person's name only with the
    /// token; a label and at least one operation (`CHANGEMENT_VIDE`); an
    /// agent's write only from the recorded revision (as [`Self::style`]);
    /// operations the core knows (`OPERATION`) on entities the recorded
    /// Outliner lists (`ENTITE_INCONNUE`); otherwise the named change and a
    /// render waiting, unless `render` is false. The fake does not know
    /// each kind's parameters, so it does not refuse an unknown one as the
    /// core does (`PARAMETRE_INCONNU`).
    fn change(&self, path: &str, scene: &str, body: &Value, joueur: Option<&str>) -> Answer {
        let actor = body["actor"].as_str().unwrap_or("inconnu");
        if !self.believed(actor, joueur) {
            return Answer {
                status: 403,
                body: json_error("seule la page de l'Atelier peut parler au nom du joueur"),
            };
        }
        let (Some(history), Some(outliner)) = (self.history(scene), self.outliner(scene)) else {
            return not_found("not a data scene");
        };
        let label = body["label"].as_str().unwrap_or_default();
        let ops = body["ops"].as_array().cloned().unwrap_or_default();
        if label.is_empty() || ops.is_empty() {
            return refusal(
                400,
                "CHANGEMENT_VIDE",
                "un changement a un libellé et au moins une opération",
                "envoyer {\"label\": \"...\", \"ops\": [...], \"expect\": \"<rev lue>\"}",
            );
        }
        if let Some(refused) = self.unexpected(scene, actor, body) {
            return refused;
        }
        let listed = |id: &str| {
            outliner["entities"]
                .as_array()
                .is_some_and(|entities| entities.iter().any(|entity| entity["id"] == id))
        };
        for op in &ops {
            match op["op"].as_str() {
                Some("set" | "remove") => {
                    let id = op["id"].as_str().unwrap_or_default();
                    if !listed(id) {
                        return refusal(
                            400,
                            "ENTITE_INCONNUE",
                            &format!("aucune entité {id}"),
                            "lire la scène : levelsmith.py scene <nom>",
                        );
                    }
                }
                Some("add" | "scene") => {}
                other => {
                    return refusal(
                        400,
                        "OPERATION",
                        &format!("opération inconnue {}", other.unwrap_or_default()),
                        "opérations : add, set, remove, scene",
                    );
                }
            }
        }
        let Ok(mut written) = self.written.lock() else {
            return Answer {
                status: 500,
                body: json_error("the fake's lock is poisoned"),
            };
        };
        written.push(Written {
            path: path.to_string(),
            body: body.clone(),
        });
        let n = history.len() + written.len();
        let job = (body["render"] != false).then(|| {
            serde_json::json!({ "id": format!("fake-{n}"), "name": scene, "state": "attente",
                                "actor": actor })
        });
        let answer = serde_json::json!({
            "change": { "id": format!("c{n}"), "rev": format!("rev_fake{n:04}"), "label": label,
                        "warnings": [] },
            "job": job,
        });
        Answer {
            status: 200,
            body: Bytes::from(serde_json::to_vec(&answer).unwrap_or_default()),
        }
    }

    /// The recorded history of `scene`, if it is a data scene.
    fn history(&self, scene: &str) -> Option<Vec<Value>> {
        self.recordings
            .body(&format!("/api/scenes/{scene}/history"))
            .and_then(|body| serde_json::from_slice::<Vec<Value>>(body).ok())
    }

    fn revert_change(
        &self,
        path: &str,
        scene: &str,
        target: Option<&str>,
        body: &Value,
        joueur: Option<&str>,
    ) -> Answer {
        let actor = body["actor"].as_str().unwrap_or("inconnu");
        let token = self
            .joueur_token
            .lock()
            .ok()
            .and_then(|token| token.clone());
        if actor == "joueur" && (token.is_none() || joueur != token.as_deref()) {
            return Answer {
                status: 403,
                body: json_error("seule la page de l'Atelier peut parler au nom du joueur"),
            };
        }
        let Some(history) = self.history(scene) else {
            return not_found("not a data scene");
        };
        let asked = target
            .or_else(|| body["id"].as_str())
            .or_else(|| body["rev"].as_str())
            .unwrap_or_default();
        let found = history
            .iter()
            .position(|change| change["id"] == asked)
            .or_else(|| history.iter().rposition(|change| change["rev"] == asked));
        let Some(index) = found else {
            return refusal(
                400,
                "CHANGEMENT_INCONNU",
                &format!("aucun changement {asked} dans {scene}"),
                "lire l'historique : levelsmith.py history <nom>",
            );
        };
        let change = &history[index];
        let label = change["label"].as_str().unwrap_or_default();
        let touched = |op: &Value| -> (String, Option<String>) {
            let key = op["key"].as_str().map(str::to_string);
            match op["op"].as_str() {
                Some("scene") => (String::from("scène"), key),
                Some("set") => (op["id"].as_str().unwrap_or_default().to_string(), key),
                _ => (op["id"].as_str().unwrap_or_default().to_string(), None),
            }
        };
        let meets = |a: &(String, Option<String>), b: &(String, Option<String>)| {
            a.0 == b.0 && (a.1.is_none() || b.1.is_none() || a.1 == b.1)
        };
        let mine: Vec<_> = ops(change).map(touched).collect();
        let mut moved: Vec<String> = Vec::new();
        let mut later: Vec<&str> = Vec::new();
        for other in &history[index + 1..] {
            let theirs: Vec<_> = ops(other).map(touched).collect();
            let hit: Vec<&(String, Option<String>)> = mine
                .iter()
                .filter(|target| theirs.iter().any(|their| meets(target, their)))
                .collect();
            if hit.is_empty() {
                continue;
            }
            later.push(other["label"].as_str().unwrap_or_default());
            for (id, key) in hit {
                let name = key
                    .as_ref()
                    .map_or_else(|| id.clone(), |key| format!("{id}.{key}"));
                if !moved.contains(&name) {
                    moved.push(name);
                }
            }
        }
        if !moved.is_empty() {
            return refusal(
                409,
                "REVERT_CONFLIT",
                &format!(
                    "{} a changé depuis « {label} » (par : {})",
                    moved.join(", "),
                    later.join("; ")
                ),
                "annuler d'abord les changements plus récents, ou corriger par un nouveau changement",
            );
        }
        let Ok(mut written) = self.written.lock() else {
            return Answer {
                status: 500,
                body: json_error("the fake's lock is poisoned"),
            };
        };
        written.push(Written {
            path: path.to_string(),
            body: body.clone(),
        });
        let n = history.len() + written.len();
        let answer = serde_json::json!({
            "change": { "id": format!("c{n}"), "rev": format!("rev_fake{n:04}"),
                        "label": revert_label(label) },
            "job": { "id": format!("fake-{n}"), "name": scene, "state": "attente", "actor": actor },
        });
        Answer {
            status: 200,
            body: Bytes::from(serde_json::to_vec(&answer).unwrap_or_default()),
        }
    }
}

/// The label of a change's revert, as the core words it
/// (`scene.py`, `revert_label`): « annule « X » », and for the revert of a
/// revert « rétablit « X » ».
fn revert_label(label: &str) -> String {
    for (undone, redone) in [("annule « ", "rétablit « "), ("rétablit « ", "annule « ")] {
        if let Some(inner) = label.strip_prefix(undone)
            && label.ends_with(" »")
        {
            return format!("{redone}{inner}");
        }
    }
    format!("annule « {label} »")
}

/// The scene's Undo and Redo on `history`, as the core finds them
/// (`scene.py`, `steps`): a change is live unless a live change reverts it;
/// Undo reverts the latest live edit (a change that reverts nothing); Redo
/// reverts the latest live revert of an edit, when no edit came after it.
pub fn steps(history: &[Value]) -> (Option<&Value>, Option<&Value>) {
    let id = |change: &Value| change["id"].as_str().unwrap_or_default().to_string();
    let reverts = |change: &Value| change["reverts"].as_str().map(str::to_string);
    let mut live: HashMap<String, bool> = HashMap::new();
    for change in history.iter().rev() {
        let own = id(change);
        let undone = history.iter().any(|other| {
            reverts(other).as_deref() == Some(own.as_str())
                && live.get(&id(other)).copied().unwrap_or(false)
        });
        live.insert(own, !undone);
    }
    let is_live = |change: &Value| live.get(&id(change)).copied().unwrap_or(false);
    let undo = history
        .iter()
        .rev()
        .find(|change| is_live(change) && reverts(change).is_none());
    let mut redo = None;
    for change in history.iter().rev() {
        let Some(target) = reverts(change) else { break };
        let target = history.iter().find(|other| id(other) == target);
        if is_live(change) && target.is_some_and(|target| reverts(target).is_none()) {
            redo = Some(change);
            break;
        }
    }
    (undo, redo)
}

/// A change an Undo or a Redo would revert, as the Outliner names it.
fn step_summary(change: Option<&Value>) -> Value {
    change.map_or(Value::Null, |change| {
        serde_json::json!({
            "id": change["id"], "label": change["label"], "actor": change["actor"],
        })
    })
}

/// A change's operations.
fn ops(change: &Value) -> impl Iterator<Item = &Value> {
    change["ops"].as_array().into_iter().flatten()
}

/// A refusal as the core words it: `{"error", "code", "message", "repair"}`,
/// its error the three together.
fn refusal(status: u16, code: &str, message: &str, repair: &str) -> Answer {
    let body = serde_json::json!({
        "error": format!("{code}: {message} Réparation : {repair}"),
        "code": code,
        "message": message,
        "repair": repair,
    });
    Answer {
        status,
        body: Bytes::from(serde_json::to_vec(&body).unwrap_or_default()),
    }
}

/// The fake, listening until dropped or stopped.
pub struct FakeService {
    url: String,
    port: u16,
    shared: Arc<Shared>,
    stop: Option<oneshot::Sender<()>>,
}

impl FakeService {
    /// Starts serving `recordings` on 127.0.0.1, on `port`, or on a free
    /// port with 0.
    pub async fn start(recordings: Recordings, port: u16) -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", port)).await?;
        let port = listener.local_addr()?.port();
        let shared = Arc::new(Shared {
            recordings,
            requests: Mutex::default(),
            failure: AtomicU16::new(0),
            joueur_token: Mutex::default(),
            written: Mutex::default(),
        });
        let (stop, stopped) = oneshot::channel();
        tokio::spawn(serve(listener, shared.clone(), stopped));
        Ok(Self {
            url: format!("http://127.0.0.1:{port}"),
            port,
            shared,
            stop: Some(stop),
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Every request received so far, as `GET /path?query`.
    pub fn requests(&self) -> Vec<String> {
        self.shared
            .requests
            .lock()
            .map(|requests| requests.clone())
            .unwrap_or_default()
    }

    /// Makes every route answer `status`, or the recordings again with `None`.
    pub fn fail_with(&self, status: Option<u16>) {
        self.shared
            .failure
            .store(status.unwrap_or(0), Ordering::SeqCst);
    }

    /// Lets a write say `joueur` with this token, sent as the header
    /// `X-Levelsmith-Joueur`, as the core started with
    /// `LEVELSMITH_JOUEUR_TOKEN` does.
    pub fn set_joueur_token(&self, token: Option<&str>) {
        if let Ok(mut held) = self.shared.joueur_token.lock() {
            *held = token.map(str::to_string);
        }
    }

    /// The writes accepted so far.
    pub fn written(&self) -> Vec<Written> {
        self.shared
            .written
            .lock()
            .map(|written| written.clone())
            .unwrap_or_default()
    }

    /// Stops listening. Connections already open end with their request.
    pub fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

impl Drop for FakeService {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn serve(listener: TcpListener, shared: Arc<Shared>, mut stopped: oneshot::Receiver<()>) {
    loop {
        let accepted = tokio::select! {
            _ = &mut stopped => return,
            accepted = listener.accept() => accepted,
        };
        let Ok((stream, _)) = accepted else { continue };
        let shared = shared.clone();
        tokio::spawn(async move {
            let service = service_fn(move |request| respond(request, shared.clone()));
            let _ = http1::Builder::new()
                .serve_connection(TokioIo::new(stream), service)
                .await;
        });
    }
}

async fn respond(
    request: Request<Incoming>,
    shared: Arc<Shared>,
) -> Result<Response<Full<Bytes>>, Infallible> {
    let path = request.uri().path().to_string();
    let query = request.uri().query().map(str::to_string);
    if let Ok(mut requests) = shared.requests.lock() {
        requests.push(match &query {
            Some(query) => format!("{} {path}?{query}", request.method()),
            None => format!("{} {path}", request.method()),
        });
    }
    let failure = shared.failure.load(Ordering::SeqCst);
    // A write on a scene: `revert`, `undo`, `redo` or `style`.
    let write = path
        .strip_prefix("/api/scenes/")
        .and_then(|rest| rest.split_once('/'))
        .filter(|(scene, action)| {
            !scene.contains('/')
                && matches!(*action, "revert" | "undo" | "redo" | "style" | "change")
        })
        .map(|(scene, action)| (scene.to_string(), action.to_string()));
    // A verdict on a deliverable.
    let judged = path
        .strip_prefix("/api/deliverables/")
        .and_then(|rest| rest.strip_suffix("/verdict"))
        .filter(|id| !id.contains('/'))
        .map(str::to_string);
    let answer = if failure != 0 {
        Answer {
            status: failure,
            body: json_error("injected failure"),
        }
    } else if let (Some(id), &Method::POST) = (&judged, request.method()) {
        let joueur = request
            .headers()
            .get("x-levelsmith-joueur")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let body = request
            .into_body()
            .collect()
            .await
            .map(|body| body.to_bytes())
            .unwrap_or_default();
        let body: Value = serde_json::from_slice(&body).unwrap_or_default();
        shared.judge(&path, id, &body, joueur.as_deref())
    } else if path == VERDICT && request.method() == Method::POST {
        let joueur = request
            .headers()
            .get("x-levelsmith-joueur")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let body = request
            .into_body()
            .collect()
            .await
            .map(|body| body.to_bytes())
            .unwrap_or_default();
        let body: Value = serde_json::from_slice(&body).unwrap_or_default();
        shared.give_verdict(&path, &body, joueur.as_deref())
    } else if path == RENDER && request.method() == Method::POST {
        let joueur = request
            .headers()
            .get("x-levelsmith-joueur")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let body = request
            .into_body()
            .collect()
            .await
            .map(|body| body.to_bytes())
            .unwrap_or_default();
        let body: Value = serde_json::from_slice(&body).unwrap_or_default();
        shared.render(&path, &body, joueur.as_deref())
    } else if path == JOBS && query.is_none() && request.method() == Method::GET {
        shared.jobs()
    } else if path == VERDICTS && request.method() == Method::GET {
        shared.verdicts(query.as_deref())
    } else if path == PAIR_NEXT && request.method() == Method::GET {
        shared.next_pair(query.as_deref())
    } else if path == PAIRS && request.method() == Method::GET {
        shared.pairs(query.as_deref())
    } else if path == PAIR && request.method() == Method::POST {
        let joueur = request
            .headers()
            .get("x-levelsmith-joueur")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let body = request
            .into_body()
            .collect()
            .await
            .map(|body| body.to_bytes())
            .unwrap_or_default();
        let body: Value = serde_json::from_slice(&body).unwrap_or_default();
        shared.answer_pair(&path, &body, joueur.as_deref())
    } else if path == DELIVERABLES && query.is_none() && request.method() == Method::GET {
        shared.deliverables()
    } else if let (Some((scene, action)), &Method::POST) = (write, request.method()) {
        let joueur = request
            .headers()
            .get("x-levelsmith-joueur")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let body = request
            .into_body()
            .collect()
            .await
            .map(|body| body.to_bytes())
            .unwrap_or_default();
        let body: Value = serde_json::from_slice(&body).unwrap_or_default();
        match action.as_str() {
            "revert" => shared.revert(&path, &scene, &body, joueur.as_deref()),
            "style" => shared.style(&path, &scene, &body, joueur.as_deref()),
            "change" => shared.change(&path, &scene, &body, joueur.as_deref()),
            redo => shared.step(&path, &scene, redo == "redo", &body, joueur.as_deref()),
        }
    } else if request.method() != Method::GET {
        Answer {
            status: 405,
            body: json_error(
                "the fake serves GET, a scene's revert, undo and redo, a verdict on a run and on a \
                 deliverable, an answer on a blind pair and a render",
            ),
        }
    } else {
        shared.recordings.answer(&path, query.as_deref())
    };
    let image = path.starts_with("/img/") || path.starts_with("/deliverable-img/");
    let kind = if image && answer.status == 200 {
        "image/png"
    } else {
        "application/json; charset=utf-8"
    };
    let mut response = Response::new(Full::new(answer.body));
    *response.status_mut() = StatusCode::from_u16(answer.status).unwrap_or(StatusCode::OK);
    if let Ok(value) = kind.parse() {
        response.headers_mut().insert("content-type", value);
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recordings_list_their_routes_and_images() {
        let recordings = Recordings::built_in().unwrap();
        assert!(recordings.paths().contains(&"/api/vignettes"));
        assert!(
            recordings
                .body("/api/scenes/v06_moulin_pastorale")
                .is_some()
        );
        let v06: Vec<_> = recordings
            .images()
            .filter(|(name, run, _)| {
                *name == "v06_moulin_pastorale" && *run == "20261217-031606-946"
            })
            .collect();
        assert_eq!(v06.len(), 8);
    }

    #[test]
    fn the_feed_answers_from_after_on() {
        let recordings = Recordings::built_in().unwrap();
        let read = |query: &str| -> Vec<Value> {
            serde_json::from_slice(&recordings.answer(ACTIVITY, Some(query)).body).unwrap()
        };
        let all = read("after=0");
        assert_eq!(all.len(), recordings.feed.len());
        let last = all.last().unwrap()["n"].as_u64().unwrap();
        assert_eq!(read(&format!("after={last}")).len(), 1);
        assert!(read(&format!("after={}", last + 1)).is_empty());
        assert_eq!(recordings.answer(ACTIVITY, Some("after=x")).status, 500);
    }

    #[test]
    fn generated_images_differ() {
        assert_ne!(image("a__b.png"), image("a__c.png"));
        assert_eq!(&image("a__b.png")[1..4], b"PNG");
    }

    /// The core's trial of Undo and Redo (`epreuves/socle.py`), on the
    /// fake's rule: two Undo walk back, two Redo come back, an edit after an
    /// Undo clears the Redo.
    #[test]
    fn undo_and_redo_are_found_as_the_core_finds_them() {
        let change = |id: &str, reverts: Option<&str>| {
            let mut change = serde_json::json!({ "id": id, "label": id, "actor": "Main" });
            if let Some(reverts) = reverts {
                change["reverts"] = reverts.into();
            }
            change
        };
        let ids = |history: &[Value]| -> (Option<String>, Option<String>) {
            let (undo, redo) = steps(history);
            let id = |change: Option<&Value>| {
                change.map(|change| change["id"].as_str().unwrap().to_string())
            };
            (id(undo), id(redo))
        };
        let mut history = vec![change("w", None), change("x", None)];
        assert_eq!(ids(&history), (Some("x".into()), None));
        history.push(change("u1", Some("x")));
        history.push(change("u2", Some("w")));
        assert_eq!(ids(&history), (None, Some("u2".into())));
        history.push(change("r1", Some("u2")));
        assert_eq!(ids(&history), (Some("w".into()), Some("u1".into())));
        history.push(change("r2", Some("u1")));
        assert_eq!(ids(&history), (Some("x".into()), None));
        history.push(change("u3", Some("x")));
        history.push(change("y", None));
        assert_eq!(ids(&history), (Some("y".into()), None));
        assert_eq!(revert_label("annule « tourne »"), "rétablit « tourne »");
        assert_eq!(revert_label("tourne"), "annule « tourne »");
    }
}
