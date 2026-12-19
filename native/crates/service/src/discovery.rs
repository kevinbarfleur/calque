//! Where the service is.
//!
//! 1. `LEVELSMITH_SERVICE_URL`, when set: the service there, as given. It is
//!    not probed here; the application's first reads say whether it answers.
//!    The application cannot write there as the person: that service does
//!    not know its token.
//! 2. Otherwise a service the application starts and owns
//!    ([`crate::OwnedService`]), on a free local port, from the game
//!    repository: `LEVELSMITH_PROJECT`, else
//!    `%USERPROFILE%\Documents\GitHub\advanced-roguelike-prototype`. It is
//!    given a fresh token ([`TOKEN_VARIABLE`]) with which the application
//!    writes as the person.
//!
//! Until 18 December 2026 a service already answering on the web Atelier's
//! address, 47830, was used as found. The application now always starts its
//! own: only then can it write as the person. The two services share the
//! core's files, so the feed, the scenes and the renders are the same; each
//! lists only the renders it queued itself.

use crate::client::{Client, Config};
use crate::error::ServiceError;
use crate::owned::{Launch, OwnedService, free_port};
use std::path::PathBuf;
use std::time::Duration;

/// Names the service to use.
pub const URL_VARIABLE: &str = "LEVELSMITH_SERVICE_URL";
/// Names the game repository the owned service runs from.
pub const PROJECT_VARIABLE: &str = "LEVELSMITH_PROJECT";
/// Gives the owned service the token of the person's writes.
pub const TOKEN_VARIABLE: &str = "LEVELSMITH_JOUEUR_TOKEN";
/// The game repository's place under the home folder.
const DEFAULT_PROJECT: [&str; 3] = ["Documents", "GitHub", "advanced-roguelike-prototype"];
/// How long an owned service may take to answer. Its first answer reads
/// every vignette's runs from disk.
pub const START_WAIT: Duration = Duration::from_secs(30);

/// What discovery looks at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The address named by [`URL_VARIABLE`].
    pub named: Option<String>,
    /// The game repository, when known.
    pub project: Option<PathBuf>,
    /// The Python that runs an owned service.
    pub python: PathBuf,
    pub start_wait: Duration,
}

impl Plan {
    /// The plan the environment gives.
    pub fn from_env() -> Self {
        let variable = |name: &str| {
            std::env::var(name)
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from);
        Self {
            named: variable(URL_VARIABLE),
            project: variable(PROJECT_VARIABLE).map(PathBuf::from).or_else(|| {
                home.map(|home| {
                    DEFAULT_PROJECT
                        .iter()
                        .fold(home, |path, part| path.join(part))
                })
            }),
            python: PathBuf::from("python"),
            start_wait: START_WAIT,
        }
    }
}

/// How the service was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Named by [`URL_VARIABLE`].
    Named,
    /// Started and owned by the application.
    Owned,
}

impl Origin {
    /// Its name in the control surface's state.
    pub fn key(self) -> &'static str {
        match self {
            Self::Named => "named",
            Self::Owned => "owned",
        }
    }
}

/// The service found.
#[derive(Debug)]
pub struct Found {
    pub client: Client,
    pub origin: Origin,
    /// The service the application started, which ends when this is dropped.
    pub owned: Option<OwnedService>,
    /// The token the owned service believes the person with
    /// ([`TOKEN_VARIABLE`]); none for a named service.
    pub token: Option<String>,
}

/// Finds the service, or starts one.
pub async fn discover(plan: &Plan, config: &Config) -> Result<Found, ServiceError> {
    if let Some(named) = &plan.named {
        let client = Client::new(named, config)?;
        log::info!(
            "using the service named by {URL_VARIABLE}: {}",
            client.address()
        );
        return Ok(Found {
            client,
            origin: Origin::Named,
            owned: None,
            token: None,
        });
    }

    let Some(project) = &plan.project else {
        return Err(ServiceError::Discovery(format!(
            "no game repository is known: set {PROJECT_VARIABLE}"
        )));
    };
    let script = Launch::script(project);
    if !script.is_file() {
        return Err(ServiceError::Discovery(format!(
            "the Levelsmith core is not at {}: set {PROJECT_VARIABLE} to the game repository",
            script.display()
        )));
    }
    let port = free_port().map_err(|error| {
        ServiceError::Discovery(format!("no free local port for the service: {error}"))
    })?;
    let token = new_token()?;
    let launch = Launch::core(project, &plan.python, port).env(TOKEN_VARIABLE, &token);
    let owned = OwnedService::start(&launch, plan.start_wait).await?;
    Ok(Found {
        client: Client::new(owned.address(), config)?,
        origin: Origin::Owned,
        owned: Some(owned),
        token: Some(token),
    })
}

/// A token nobody else can guess: 16 random bytes, in hexadecimal.
fn new_token() -> Result<String, ServiceError> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|error| {
        ServiceError::Discovery(format!("no random token for the service: {error}"))
    })?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_named_service_is_used_as_given() {
        let plan = Plan {
            named: Some("http://127.0.0.1:9/".into()),
            project: None,
            python: PathBuf::from("python"),
            start_wait: START_WAIT,
        };
        let found = discover(&plan, &Config::default()).await.unwrap();
        assert_eq!(found.origin, Origin::Named);
        assert_eq!(found.client.address(), "http://127.0.0.1:9");
        assert!(found.owned.is_none());
    }

    #[tokio::test]
    async fn without_a_project_nothing_is_started() {
        let plan = Plan {
            named: None,
            project: None,
            python: PathBuf::from("python"),
            start_wait: START_WAIT,
        };
        let error = discover(&plan, &Config::default()).await.unwrap_err();
        assert!(error.to_string().contains(PROJECT_VARIABLE), "{error}");
    }

    #[tokio::test]
    async fn a_project_without_the_core_says_where_it_looked() {
        let project = std::env::temp_dir().join("levelsmith-no-core-here");
        let plan = Plan {
            named: None,
            project: Some(project.clone()),
            python: PathBuf::from("python"),
            start_wait: START_WAIT,
        };
        let error = discover(&plan, &Config::default()).await.unwrap_err();
        assert!(error.to_string().contains("serveur.py"), "{error}");
        assert!(error.is_unreachable());
    }
}
