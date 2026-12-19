//! The fake's binary, started as the application starts its own service:
//! through `service::OwnedService`, with no console window, until it
//! answers, and ended when the application lets it go.

use service::{Client, Config, Launch, OwnedService, free_port};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn launch(port: u16) -> Launch {
    Launch {
        program: PathBuf::from(env!("CARGO_BIN_EXE_fake-service")),
        args: vec!["--port".into(), port.to_string()],
        directory: None,
        port,
        env: Vec::new(),
    }
}

/// The token an owned service is started with reaches it: the person's
/// writes are believed with it, and only with it.
#[tokio::test]
async fn the_owned_service_believes_the_person_with_its_token() {
    use service::{JOUEUR_HEADER, PERSON, ServiceError, Writer};
    assert_eq!(JOUEUR_HEADER, "X-Levelsmith-Joueur");
    let port = free_port().unwrap();
    let owned = OwnedService::start(
        &launch(port).env("LEVELSMITH_JOUEUR_TOKEN", "a-token"),
        Duration::from_secs(20),
    )
    .await
    .unwrap();
    let client = Client::new(owned.address(), &Config::default()).unwrap();
    let person = |token: &str| {
        client.clone().writing_as(Writer {
            actor: PERSON.into(),
            token: Some(token.into()),
        })
    };
    let reverted = person("a-token")
        .revert("v06_moulin_pastorale", "c11")
        .await
        .unwrap();
    assert_eq!(reverted.change.label, "annule « le style « doux_fleurs » »");
    let error = person("another")
        .revert("v06_moulin_pastorale", "c11")
        .await
        .unwrap_err();
    assert!(
        matches!(&error, ServiceError::Status { status: 403, .. }),
        "{error}"
    );
}

#[tokio::test]
async fn an_owned_service_answers_then_ends_with_its_owner() {
    let port = free_port().unwrap();
    let owned = OwnedService::start(&launch(port), Duration::from_secs(20))
        .await
        .unwrap();
    assert_eq!(owned.address(), format!("http://127.0.0.1:{port}"));
    assert_ne!(owned.pid(), 0);
    let client = Client::new(owned.address(), &Config::probe()).unwrap();
    assert_eq!(client.vignettes().await.unwrap().len(), 6);
    // What it printed reached the log and is kept.
    let started = Instant::now();
    while owned.last_lines().is_empty() && started.elapsed() < Duration::from_secs(5) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        owned.last_lines()[0].contains("fake service on"),
        "{:?}",
        owned.last_lines()
    );

    drop(owned);
    let started = Instant::now();
    loop {
        if client.probe().await.is_err() {
            break;
        }
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the service still answers after its owner let it go"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn a_service_that_stops_at_once_says_why() {
    let port = free_port().unwrap();
    let mut broken = launch(port);
    broken.args = vec!["--colour".into(), "red".into()];
    let error = OwnedService::start(&broken, Duration::from_secs(20))
        .await
        .unwrap_err();
    let text = error.to_string();
    assert!(text.contains("stopped as it started"), "{text}");
    assert!(text.contains("--colour"), "{text}");
}
