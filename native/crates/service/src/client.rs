//! The asynchronous client of the service's read-only routes.
//!
//! One [`Client`] per service address; clones share its connections. Every
//! call names its operation in its errors, so a failure the window shows
//! says what it was doing. Path segments are escaped, so a name with a
//! space or a slash cannot reach another route.
//!
//! | Call | Route |
//! | --- | --- |
//! | [`Client::vignettes`] | `GET /api/vignettes` |
//! | [`Client::runs`] | `GET /api/vignettes/<name>/runs` |
//! | [`Client::run`] | `GET /api/vignettes/<name>/runs/<run>` |
//! | [`Client::scene`] | `GET /api/scenes/<name>` (none for a recipe) |
//! | [`Client::history`] | `GET /api/scenes/<name>/history` |
//! | [`Client::activity`] | `GET /api/activity?after=<n>` |
//! | [`Client::jobs`] | `GET /api/jobs` |
//! | [`Client::verdicts`] | `GET /api/verdicts` |
//! | [`Client::image`] | `GET /img/<name>/<run>/<file>` |
//! | [`Client::deliverables`] | `GET /api/deliverables` |
//! | [`Client::deliverable_image`] | `GET /deliverable-img/<id>/<file>` |
//! | [`Client::judge`] | `POST /api/deliverables/<id>/verdict` |

use crate::error::READ_ONLY;
use crate::error::ServiceError;
use crate::model::{
    ActivityEntry, BlindPair, Change, Choice, CostSweep, Deliverable, DeliverableVerdict, Engine,
    EntityDetail, Job, Outliner, PairAnswer, Place, Plan, Project, Reverted, Run, RunDetail,
    StepKind, Style, Styled, Verdict, Vignette, Winner,
};
use reqwest::{StatusCode, Url};
use serde::de::DeserializeOwned;
use std::time::Duration;

/// What the service answers when a vignette is a recipe, not a data scene.
const NOT_A_SCENE: &str = "not a data scene";

/// Limits of the client's requests.
#[derive(Clone, Debug)]
pub struct Config {
    pub connect_timeout: Duration,
    /// Deadline of a whole request, an image's included.
    pub request_timeout: Duration,
    /// How long an unused connection stays open.
    pub pool_idle_timeout: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            // The service listens on this machine: a refused or silent
            // connection is known at once.
            connect_timeout: Duration::from_secs(2),
            request_timeout: Duration::from_secs(20),
            pool_idle_timeout: Duration::from_secs(30),
        }
    }
}

impl Config {
    /// The limits of a probe, which must tell quickly whether anything
    /// answers.
    pub fn probe() -> Self {
        Self {
            connect_timeout: Duration::from_millis(800),
            request_timeout: Duration::from_secs(3),
            ..Self::default()
        }
    }
}

/// Who a client's writes are made by, as the service records them.
///
/// The person is `joueur`, which the service believes only with the token
/// it was started with (`LEVELSMITH_JOUEUR_TOKEN`, sent as the header
/// [`JOUEUR_HEADER`]): an agent never borrows the person's name. Anyone else
/// names itself and needs no token.
#[derive(Clone, PartialEq, Eq)]
pub struct Writer {
    pub actor: String,
    pub token: Option<String>,
}

impl std::fmt::Debug for Writer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The token is a secret: never in a log.
        formatter
            .debug_struct("Writer")
            .field("actor", &self.actor)
            .field("token", &self.token.as_ref().map(|_| "…"))
            .finish()
    }
}

/// The person's name in the service's records.
pub const PERSON: &str = "joueur";
/// The header that proves a write comes from the person.
pub const JOUEUR_HEADER: &str = "X-Levelsmith-Joueur";

/// A client of one service.
#[derive(Clone, Debug)]
pub struct Client {
    http: reqwest::Client,
    base: Url,
    writer: Option<Writer>,
}

impl Client {
    /// A client of the service at `address`, such as `http://127.0.0.1:47830`.
    pub fn new(address: &str, config: &Config) -> Result<Self, ServiceError> {
        let mut base =
            Url::parse(address.trim()).map_err(|_| ServiceError::Address(address.to_string()))?;
        if !matches!(base.scheme(), "http" | "https") || base.cannot_be_a_base() {
            return Err(ServiceError::Address(address.to_string()));
        }
        // Segments are appended to the base's path, so it ends without a slash.
        let path = base.path().trim_end_matches('/').to_string();
        base.set_path(&path);
        base.set_query(None);
        let http = reqwest::Client::builder()
            .connect_timeout(config.connect_timeout)
            .timeout(config.request_timeout)
            .pool_idle_timeout(config.pool_idle_timeout)
            // The service is local: a proxy from the environment must not
            // carry its requests elsewhere.
            .no_proxy()
            .build()
            .map_err(|error| ServiceError::Discovery(format!("no HTTP client: {error}")))?;
        Ok(Self {
            http,
            base,
            writer: None,
        })
    }

    /// The same client, writing as `writer`.
    pub fn writing_as(mut self, writer: Writer) -> Self {
        self.writer = Some(writer);
        self
    }

    /// Who this client writes as, if it may write.
    pub fn writer(&self) -> Option<&Writer> {
        self.writer.as_ref()
    }

    /// Undoes one named change of the data scene `scene` by a new change,
    /// then the service renders the scene again. `change` is a change's id
    /// (`c11`) or a revision, meaning its latest change. The service refuses
    /// when a later change touched what this one changed
    /// ([`ServiceError::Refused`], code `REVERT_CONFLIT`).
    pub async fn revert(&self, scene: &str, change: &str) -> Result<Reverted, ServiceError> {
        let operation = format!("reverting {change} of {scene}");
        let body = serde_json::json!({ "id": change });
        self.post_json(
            &operation,
            self.url(&["api", "scenes", scene, "revert"]),
            body,
        )
        .await
    }

    /// Gives the scene the style `style` (`jeu` for the game's own) as a
    /// named change, which the core writes at once into the places dressed
    /// from the scene, then renders the scene again. `expect` is the
    /// revision read: the core refuses with `REVISION_PERIMEE` when the
    /// scene moved since, `STYLE_INCONNU` for a style it does not know, and
    /// `EXPECT_REQUIS` when an agent gives none.
    pub async fn style(
        &self,
        scene: &str,
        style: &str,
        expect: Option<&str>,
    ) -> Result<Styled, ServiceError> {
        let operation = format!("giving {scene} the style {style}");
        let body = serde_json::json!({ "style": style, "expect": expect });
        self.post_json(
            &operation,
            self.url(&["api", "scenes", scene, "style"]),
            body,
        )
        .await
    }

    /// A named change of the data scene `scene`, its operations as the core
    /// reads them (`{"op": "set", "id", "key", "value"}`, `add`, `remove`,
    /// `scene`), refused whole when one fails or the scene no longer builds
    /// (`PARAMETRE_INCONNU`, `ENTITE_INCONNUE`), then the service renders
    /// the scene again. `expect` is the revision read: the core refuses
    /// with `REVISION_PERIMEE` when the scene moved since, and
    /// `EXPECT_REQUIS` when an agent gives none.
    pub async fn change(
        &self,
        scene: &str,
        label: &str,
        ops: &[serde_json::Value],
        expect: Option<&str>,
    ) -> Result<Reverted, ServiceError> {
        let operation = format!("changing {scene}: {label}");
        let body = serde_json::json!({ "label": label, "ops": ops, "expect": expect });
        self.post_json(
            &operation,
            self.url(&["api", "scenes", scene, "change"]),
            body,
        )
        .await
    }

    /// The scene's Undo or Redo, as the core finds them ([`Outliner::undo`]
    /// and [`Outliner::redo`]), by a revert, then the service renders the
    /// scene again. The service refuses with `RIEN_A_ANNULER` or
    /// `RIEN_A_REFAIRE` when there is none, and as a revert does otherwise.
    pub async fn step(&self, scene: &str, kind: StepKind) -> Result<Reverted, ServiceError> {
        let operation = format!("{} {scene}", kind.doing());
        self.post_json(
            &operation,
            self.url(&["api", "scenes", scene, kind.key()]),
            serde_json::json!({}),
        )
        .await
    }

    /// The person's verdict on a deliverable, with a note for the agent.
    /// Only the person's verdict (`joueur`, with the token) sets the
    /// deliverable's state; an agent's is kept apart.
    pub async fn judge(
        &self,
        deliverable: &str,
        choice: Choice,
        note: &str,
    ) -> Result<DeliverableVerdict, ServiceError> {
        let operation = format!("judging the deliverable {deliverable}");
        let body = serde_json::json!({ "choice": choice, "note": note });
        self.post_json(
            &operation,
            self.url(&["api", "deliverables", deliverable, "verdict"]),
            body,
        )
        .await
    }

    /// A verdict on a run of the study `name`: on the whole run, or on one
    /// light and one view of it, with a note (`POST /api/verdict`). The
    /// core records it under the writer's name; the person's is `joueur`.
    pub async fn verdict(
        &self,
        name: &str,
        run: &str,
        choice: Choice,
        note: &str,
        light: Option<&str>,
        view: Option<&str>,
    ) -> Result<Verdict, ServiceError> {
        let operation = format!("giving a verdict on {name}, run {run}");
        let body = serde_json::json!({
            "name": name,
            "run": run,
            "choice": choice,
            "note": note,
            "variant": light,
            "view": view,
        });
        self.post_json(&operation, self.url(&["api", "verdict"]), body)
            .await
    }

    /// Queues a render of the study `name` (`POST /api/render`): the core
    /// renders one study at a time, Godot hidden, and the feed says when it
    /// starts and ends.
    pub async fn render(&self, name: &str) -> Result<Job, ServiceError> {
        let operation = format!("queueing a render of {name}");
        let body = serde_json::json!({ "name": name });
        self.post_json(&operation, self.url(&["api", "render"]), body)
            .await
    }

    /// A blind pair to judge on the study `name`, or on any study: the same
    /// view under two runs or lights, sides drawn at random; none once no
    /// view has two (`GET /api/pair/next`).
    pub async fn pair_next(&self, name: Option<&str>) -> Result<Option<BlindPair>, ServiceError> {
        let mut url = self.url(&["api", "pair", "next"]);
        if let Some(name) = name {
            url.query_pairs_mut().append_pair("name", name);
        }
        self.get_json("drawing a blind pair", url).await
    }

    /// The answer on a blind pair: the side that reads better, or `Equal`,
    /// with a note (`POST /api/pair`). The core records it under the
    /// writer's name; the person's is `joueur`.
    pub async fn pair(
        &self,
        pair: &BlindPair,
        winner: Winner,
        note: &str,
    ) -> Result<PairAnswer, ServiceError> {
        let operation = format!("answering a blind pair on {}", pair.left.name);
        let body = serde_json::json!({
            "left": pair.left,
            "right": pair.right,
            "winner": winner,
            "note": note,
        });
        self.post_json(&operation, self.url(&["api", "pair"]), body)
            .await
    }

    /// The answers given on blind pairs, oldest first, those on `name`
    /// only when it is given (`GET /api/pairs`).
    pub async fn pairs(&self, name: Option<&str>) -> Result<Vec<PairAnswer>, ServiceError> {
        let mut url = self.url(&["api", "pairs"]);
        if let Some(name) = name {
            url.query_pairs_mut().append_pair("name", name);
        }
        self.get_json("reading the blind pairs", url).await
    }

    /// What agents handed over, newest first, with the person's verdicts.
    pub async fn deliverables(&self) -> Result<Vec<Deliverable>, ServiceError> {
        self.get_json(
            "listing the deliverables",
            self.url(&["api", "deliverables"]),
        )
        .await
    }

    /// One image of a deliverable (`before__<capture>`, `after__<capture>`,
    /// `board.png`), as the PNG file's bytes.
    pub async fn deliverable_image(
        &self,
        deliverable: &str,
        file: &str,
    ) -> Result<Vec<u8>, ServiceError> {
        let operation = format!("reading the image {file} of the deliverable {deliverable}");
        let response = self
            .send(
                &operation,
                self.url(&["deliverable-img", deliverable, file]),
            )
            .await?;
        let bytes = response
            .bytes()
            .await
            .map_err(|error| transport(&operation, &error))?;
        Ok(bytes.to_vec())
    }

    /// The service's address, as given.
    pub fn address(&self) -> &str {
        self.base.as_str().trim_end_matches('/')
    }

    /// The URL of a route made of `segments`, each escaped.
    pub fn url(&self, segments: &[&str]) -> Url {
        let mut url = self.base.clone();
        url.path_segments_mut()
            .expect("the base is checked to take segments")
            .pop_if_empty()
            .extend(segments);
        url
    }

    /// The URL of a run's image.
    pub fn image_url(&self, name: &str, run: &str, file: &str) -> Url {
        self.url(&["img", name, run, file])
    }

    pub async fn vignettes(&self) -> Result<Vec<Vignette>, ServiceError> {
        self.get_json("listing the vignettes", self.url(&["api", "vignettes"]))
            .await
    }

    /// The runs of a vignette, newest first.
    pub async fn runs(&self, name: &str) -> Result<Vec<Run>, ServiceError> {
        let operation = format!("listing the runs of {name}");
        self.get_json(&operation, self.url(&["api", "vignettes", name, "runs"]))
            .await
    }

    /// A run's lights, views, images and verdicts.
    pub async fn run(&self, name: &str, run: &str) -> Result<RunDetail, ServiceError> {
        let operation = format!("reading run {run} of {name}");
        self.get_json(
            &operation,
            self.url(&["api", "vignettes", name, "runs", run]),
        )
        .await
    }

    /// A data scene's Outliner, or `None` when the vignette is a recipe.
    pub async fn scene(&self, name: &str) -> Result<Option<Outliner>, ServiceError> {
        let operation = format!("reading the scene of {name}");
        match self
            .get_json(&operation, self.url(&["api", "scenes", name]))
            .await
        {
            Ok(outliner) => Ok(Some(outliner)),
            Err(ServiceError::NotFound { detail, .. }) if detail == NOT_A_SCENE => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// A data scene's plan seen from above, or `None` when the vignette is
    /// a recipe.
    pub async fn plan(&self, name: &str) -> Result<Option<Plan>, ServiceError> {
        let operation = format!("reading the plan of {name}");
        match self
            .get_json(&operation, self.url(&["api", "scenes", name, "plan"]))
            .await
        {
            Ok(plan) => Ok(Some(plan)),
            Err(ServiceError::NotFound { detail, .. }) if detail == NOT_A_SCENE => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// The plan of a zone of the dedale, from its author source, or `None`
    /// for a place the core has no plan of (`PAS_DE_PLAN`).
    pub async fn place_plan(&self, name: &str) -> Result<Option<Plan>, ServiceError> {
        let operation = format!("reading the plan of {name}");
        match self
            .get_json(&operation, self.url(&["api", "places", name, "plan"]))
            .await
        {
            Ok(plan) => Ok(Some(plan)),
            Err(ServiceError::NotFound { .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// A data scene's named changes, oldest first, as the service keeps them.
    pub async fn history(&self, name: &str) -> Result<Vec<Change>, ServiceError> {
        let operation = format!("reading the changes of {name}");
        self.get_json(&operation, self.url(&["api", "scenes", name, "history"]))
            .await
    }

    /// The feed's entries from `after` on, oldest first; at most the last
    /// 200 the service keeps for one read.
    pub async fn activity(&self, after: u64) -> Result<Vec<ActivityEntry>, ServiceError> {
        let mut url = self.url(&["api", "activity"]);
        url.query_pairs_mut()
            .append_pair("after", &after.to_string());
        self.get_json("reading the activity", url).await
    }

    pub async fn jobs(&self) -> Result<Vec<Job>, ServiceError> {
        self.get_json("reading the render queue", self.url(&["api", "jobs"]))
            .await
    }

    pub async fn verdicts(&self) -> Result<Vec<Verdict>, ServiceError> {
        self.get_json("reading the verdicts", self.url(&["api", "verdicts"]))
            .await
    }

    /// The places' measured costs, oldest first (`levelsmith.py game cost`).
    pub async fn costs(&self) -> Result<Vec<CostSweep>, ServiceError> {
        self.get_json("reading the costs", self.url(&["api", "costs"]))
            .await
    }

    /// Every place of the game the player can walk: zones, assembled places,
    /// then studies.
    pub async fn places(&self) -> Result<Vec<Place>, ServiceError> {
        self.get_json("listing the places", self.url(&["api", "places"]))
            .await
    }

    /// The game's Godot engine and project folder.
    pub async fn engine(&self) -> Result<Engine, ServiceError> {
        self.get_json("reading the game's engine", self.url(&["api", "engine"]))
            .await
    }

    /// The game project: name, branch, commit.
    pub async fn project(&self) -> Result<Project, ServiceError> {
        self.get_json("reading the game project", self.url(&["api", "project"]))
            .await
    }

    /// One entity of a data scene with its parameters.
    pub async fn entity(&self, scene: &str, id: &str) -> Result<EntityDetail, ServiceError> {
        let operation = format!("reading the entity {id} of {scene}");
        self.get_json(
            &operation,
            self.url(&["api", "scenes", scene, "entity", id]),
        )
        .await
    }

    /// The styles of the style layer.
    pub async fn styles(&self) -> Result<Vec<Style>, ServiceError> {
        self.get_json("listing the styles", self.url(&["api", "styles"]))
            .await
    }

    /// A run's image, as the PNG file's bytes.
    pub async fn image(&self, name: &str, run: &str, file: &str) -> Result<Vec<u8>, ServiceError> {
        let operation = format!("reading the image {file} of run {run}");
        let response = self
            .send(&operation, self.image_url(name, run, file))
            .await?;
        let bytes = response
            .bytes()
            .await
            .map_err(|error| transport(&operation, &error))?;
        Ok(bytes.to_vec())
    }

    /// Whether a Levelsmith service answers at this address: the list of
    /// vignettes reads as one.
    pub async fn probe(&self) -> Result<(), ServiceError> {
        self.vignettes().await.map(|_| ())
    }

    async fn send(&self, operation: &str, url: Url) -> Result<reqwest::Response, ServiceError> {
        let response = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|error| transport(operation, &error))?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        let body = response.text().await.unwrap_or_default();
        let detail = server_error(&body).unwrap_or_else(|| {
            status
                .canonical_reason()
                .unwrap_or("no reason given")
                .to_string()
        });
        Err(if status == StatusCode::NOT_FOUND {
            ServiceError::NotFound {
                operation: operation.to_string(),
                detail,
            }
        } else {
            ServiceError::Status {
                operation: operation.to_string(),
                status: status.as_u16(),
                detail,
            }
        })
    }

    /// Posts `body` as this client's writer, its `actor` added, and reads
    /// the answer. A refusal the service explains (`{"error", "code",
    /// "repair"}`) is [`ServiceError::Refused`].
    async fn post_json<T: DeserializeOwned>(
        &self,
        operation: &str,
        url: Url,
        mut body: serde_json::Value,
    ) -> Result<T, ServiceError> {
        let Some(writer) = &self.writer else {
            return Err(ServiceError::Refused {
                operation: operation.to_string(),
                code: READ_ONLY.to_string(),
                detail: "this client has no writer".to_string(),
                repair: None,
            });
        };
        body["actor"] = serde_json::Value::String(writer.actor.clone());
        let mut request = self.http.post(url).json(&body);
        if let Some(token) = &writer.token {
            request = request.header(JOUEUR_HEADER, token);
        }
        let response = request
            .send()
            .await
            .map_err(|error| transport(operation, &error))?;
        let status = response.status();
        let bytes = response
            .bytes()
            .await
            .map_err(|error| transport(operation, &error))?;
        if !status.is_success() {
            let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
            let text = |key: &str| {
                value
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .map(|text| text.trim().to_string())
                    .filter(|text| !text.is_empty())
            };
            // The core's sentence alone, without its code and repair, which
            // come apart; else its whole error.
            let detail = text("message")
                .or_else(|| text("error"))
                .unwrap_or_else(|| {
                    status
                        .canonical_reason()
                        .unwrap_or("no reason given")
                        .to_string()
                });
            return Err(match text("code") {
                Some(code) => ServiceError::Refused {
                    operation: operation.to_string(),
                    code,
                    detail,
                    repair: text("repair"),
                },
                None if status == StatusCode::NOT_FOUND => ServiceError::NotFound {
                    operation: operation.to_string(),
                    detail,
                },
                None => ServiceError::Status {
                    operation: operation.to_string(),
                    status: status.as_u16(),
                    detail,
                },
            });
        }
        serde_json::from_slice(&bytes).map_err(|error| ServiceError::Decode {
            operation: operation.to_string(),
            detail: error.to_string(),
        })
    }

    async fn get_json<T: DeserializeOwned>(
        &self,
        operation: &str,
        url: Url,
    ) -> Result<T, ServiceError> {
        let response = self.send(operation, url).await?;
        let bytes = response
            .bytes()
            .await
            .map_err(|error| transport(operation, &error))?;
        serde_json::from_slice(&bytes).map_err(|error| ServiceError::Decode {
            operation: operation.to_string(),
            detail: error.to_string(),
        })
    }
}

/// The service's own words for a failure: `{"error": "..."}`.
fn server_error(body: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    value
        .get("error")?
        .as_str()
        .map(|text| text.trim().to_string())
}

fn transport(operation: &str, error: &reqwest::Error) -> ServiceError {
    let detail = if error.is_timeout() {
        "it took too long".to_string()
    } else if error.is_connect() {
        "nothing accepts connections there".to_string()
    } else {
        // The innermost cause says the most; the URL is in the operation's
        // context already.
        let mut cause: &dyn std::error::Error = error;
        while let Some(next) = cause.source() {
            cause = next;
        }
        cause.to_string()
    };
    ServiceError::Transport {
        operation: operation.to_string(),
        detail,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_are_escaped_under_the_base() {
        let client = Client::new("http://127.0.0.1:47830/", &Config::default()).unwrap();
        assert_eq!(client.address(), "http://127.0.0.1:47830");
        assert_eq!(
            client.url(&["api", "vignettes", "a b/c", "runs"]).as_str(),
            "http://127.0.0.1:47830/api/vignettes/a%20b%2Fc/runs"
        );
        let prefixed = Client::new("http://127.0.0.1:9/levelsmith/", &Config::default()).unwrap();
        assert_eq!(
            prefixed.image_url("v06", "r1", "x__y.png").as_str(),
            "http://127.0.0.1:9/levelsmith/img/v06/r1/x__y.png"
        );
    }

    #[test]
    fn an_address_must_be_an_http_url() {
        for address in ["", "127.0.0.1:47830", "ftp://host", "mailto:someone"] {
            assert_eq!(
                Client::new(address, &Config::default()).unwrap_err(),
                ServiceError::Address(address.to_string()),
                "{address}"
            );
        }
    }

    #[test]
    fn the_service_s_error_text_is_kept() {
        assert_eq!(
            server_error("{\"error\": \"not a data scene\"}").as_deref(),
            Some("not a data scene")
        );
        assert_eq!(server_error("<html>"), None);
    }
}
