//! The server and the client over the real local transport.

mod common;

use common::{Mock, PNG_SIGNATURE, Streaming, eventually, node, start, start_with};
use control::api::*;
use control::methods as m;
use control::protocol::{Incoming, MAX_REQUEST_BYTES, Request, RequestId};
use control::wire::{Role, StateFlag};
use control::{
    Client, ClientError, Connection, Discovery, ErrorCode, PROTOCOL_VERSION, Server, ServerOptions,
    StartError, SubscriptionMessage,
};
use serde_json::{Value, json};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

async fn client(server: &Server) -> Client {
    Client::connect(server.discovery()).await.unwrap()
}

async fn raw(server: &Server) -> Connection {
    Connection::open(server.endpoint(), Some(server.discovery().pid))
        .await
        .unwrap()
}

/// Reads the next response, which must exist.
async fn response(connection: &mut Connection) -> control::protocol::Response {
    match tokio::time::timeout(Duration::from_secs(10), connection.receive())
        .await
        .expect("an answer in time")
        .unwrap()
    {
        Some(Incoming::Response(response)) => response,
        other => panic!("expected a response, got {other:?}"),
    }
}

/// The connection is closed by the server within a few seconds.
async fn closes(connection: &mut Connection) {
    let next = tokio::time::timeout(Duration::from_secs(10), connection.receive())
        .await
        .expect("the server closes the connection");
    assert!(matches!(next, Ok(None) | Err(_)), "{next:?}");
}

fn auth_line(token: &str) -> String {
    json!({"id": 1, "method": "auth", "params": {"token": token, "protocol": PROTOCOL_VERSION}})
        .to_string()
}

#[tokio::test]
async fn every_method_answers_through_the_client() {
    let (server, mock, _directory) = start().await;
    let mut client = client(&server).await;
    assert_eq!(client.server().app_version, "9.9.9");
    assert_eq!(client.server().pid, std::process::id());

    let info = client.call::<m::AppInfo>(Empty {}).await.unwrap();
    assert_eq!(
        (info.name.as_str(), info.version.as_str()),
        ("Test app", "9.9.9")
    );
    assert_eq!(info.pid, std::process::id());
    assert_eq!(info.protocol, PROTOCOL_VERSION);
    let paths = client.call::<m::ProfilePaths>(Empty {}).await.unwrap();
    assert_eq!(paths.control, server.discovery_path());
    assert!(paths.files.contains_key("log"));

    let windows = client.call::<m::WindowList>(Empty {}).await.unwrap();
    assert_eq!(windows.windows[0].id, WindowId(1));
    client
        .call::<m::WindowFocus>(WindowParams::default())
        .await
        .unwrap();
    let missing = client
        .call::<m::WindowFocus>(WindowParams {
            window: Some(WindowId(9)),
        })
        .await
        .unwrap_err();
    assert_eq!(missing.code(), Some(ErrorCode::NotFound));
    let resized = client
        .call::<m::WindowResize>(ResizeParams {
            window: None,
            width: 900.,
            height: 700.,
        })
        .await
        .unwrap();
    assert_eq!((resized.bounds.width, resized.bounds.height), (900., 700.));
    let refused = client
        .call::<m::WindowResize>(ResizeParams {
            window: None,
            width: -1.,
            height: 700.,
        })
        .await
        .unwrap_err();
    assert_eq!(refused.code(), Some(ErrorCode::InvalidParams));
    let moved = client
        .call::<m::WindowMove>(MoveParams {
            window: None,
            x: -5.,
            y: 8.,
        })
        .await
        .unwrap();
    assert_eq!((moved.bounds.x, moved.bounds.y), (-5., 8.));
    for result in [
        client
            .call::<m::WindowMinimize>(WindowParams::default())
            .await,
        client
            .call::<m::WindowMaximize>(WindowParams::default())
            .await,
        client.call::<m::WindowClose>(WindowParams::default()).await,
    ] {
        assert_eq!(result.unwrap(), Empty {});
    }
    let scheme = client
        .call::<m::WindowScheme>(SchemeParams {
            window: None,
            scheme: Some(Scheme::Light),
        })
        .await
        .unwrap();
    assert_eq!(scheme.scheme, Scheme::Light);

    let tree = client.call::<m::UiTree>(Query::default()).await.unwrap();
    assert_eq!(tree.nodes.len(), 5);
    let rows = client
        .call::<m::UiFind>(Query {
            role: vec![Role::Row],
            ..Query::default()
        })
        .await
        .unwrap();
    assert_eq!(rows.nodes[0].id, "sidebar.row.s1");
    let filtered = client
        .call::<m::UiTree>(Query {
            states: [(StateFlag::Selected, true)].into(),
            ..Query::default()
        })
        .await
        .unwrap();
    let ids: Vec<_> = filtered.nodes.iter().map(|node| node.id.as_str()).collect();
    assert_eq!(ids, ["sidebar", "sidebar.row.s1"]);
    let row = client
        .call::<m::UiGet>(GetParams {
            window: None,
            id: "sidebar.row.s1".into(),
        })
        .await
        .unwrap();
    assert_eq!(row.command.as_deref(), Some("chat.open"));
    let gone = client
        .call::<m::UiGet>(GetParams {
            window: None,
            id: "gone".into(),
        })
        .await
        .unwrap_err();
    assert_eq!(gone.code(), Some(ErrorCode::NotFound));

    let target = Target::Id("sidebar.search".into());
    let clicked = client
        .call::<m::UiClick>(ClickParams {
            window: None,
            target: target.clone(),
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            count: 2,
        })
        .await
        .unwrap();
    assert_eq!(clicked.id.as_deref(), Some("sidebar.search"));
    assert_eq!((clicked.x, clicked.y), (100., 20.));
    assert_eq!(mock.calls_of("ui.click")[0]["count"], 2);
    let triple_and_more = client
        .call::<m::UiClick>(ClickParams {
            window: None,
            target: target.clone(),
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            count: 4,
        })
        .await
        .unwrap_err();
    assert_eq!(triple_and_more.code(), Some(ErrorCode::InvalidParams));
    client
        .call::<m::UiHover>(HoverParams {
            window: None,
            target: target.clone(),
            modifiers: Modifiers::default(),
        })
        .await
        .unwrap();
    client
        .call::<m::UiPress>(PressParams {
            window: None,
            target: target.clone(),
            button: MouseButton::Right,
            modifiers: Modifiers::default(),
        })
        .await
        .unwrap();
    let released = client
        .call::<m::UiRelease>(ReleaseParams::default())
        .await
        .unwrap();
    assert_eq!(released.id, None);
    let dragged = client
        .call::<m::UiDrag>(DragParams {
            window: None,
            from: target.clone(),
            to: Target::Point(control::wire::Point::new(5., 110.)),
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
            steps: 3,
        })
        .await
        .unwrap();
    assert_eq!(dragged.to.id.as_deref(), Some("pane.1"));
    client
        .call::<m::UiScroll>(ScrollParams {
            window: None,
            target: target.clone(),
            dx: 0.,
            dy: -40.,
            unit: ScrollUnit::Pixels,
            modifiers: Modifiers::default(),
        })
        .await
        .unwrap();
    client
        .call::<m::UiFocus>(FocusParams {
            window: None,
            id: "pane.1.composer.input".into(),
        })
        .await
        .unwrap();
    client
        .call::<m::UiKey>(KeyParams {
            window: None,
            keys: vec!["ctrl-k".into(), "escape".into()],
        })
        .await
        .unwrap();
    let bad_key = client
        .call::<m::UiKey>(KeyParams {
            window: None,
            keys: vec!["hyper-k".into()],
        })
        .await
        .unwrap_err();
    assert_eq!(bad_key.code(), Some(ErrorCode::InvalidParams));
    assert_eq!(
        mock.calls_of("ui.key").len(),
        1,
        "a bad keystroke never reaches the app"
    );
    client
        .call::<m::UiType>(TypeParams {
            window: None,
            text: "héllo\nça va ?".into(),
            id: Some("pane.1.composer.input".into()),
        })
        .await
        .unwrap();
    assert_eq!(mock.calls_of("ui.type")[0]["text"], "héllo\nça va ?");
    let shot = client
        .call::<m::UiScreenshot>(ScreenshotParams::default())
        .await
        .unwrap();
    assert!(shot.png.starts_with(&PNG_SIGNATURE));
    assert_eq!((shot.width, shot.height), (40, 30));

    let commands = client
        .call::<m::CommandList>(CommandListParams {
            window: None,
            enabled_only: true,
        })
        .await
        .unwrap();
    assert_eq!(commands.commands.len(), 1);
    client
        .call::<m::CommandRun>(CommandRunParams {
            window: None,
            id: "split.toggle".into(),
            args: Default::default(),
        })
        .await
        .unwrap();
    let disabled = client
        .call::<m::CommandRun>(CommandRunParams {
            window: None,
            id: "chat.new".into(),
            args: Default::default(),
        })
        .await
        .unwrap_err();
    assert_eq!(disabled.code(), Some(ErrorCode::Disabled));

    let state = client
        .call::<m::StateGet>(StateParams {
            path: Some("connection.status".into()),
        })
        .await
        .unwrap();
    assert_eq!(state, json!("connected"));
    let whole = client
        .call::<m::StateGet>(StateParams::default())
        .await
        .unwrap();
    assert_eq!(whole["panes"][0]["chat"]["session"], "s1");
    let nowhere = client
        .call::<m::StateGet>(StateParams {
            path: Some("nowhere".into()),
        })
        .await
        .unwrap_err();
    assert_eq!(nowhere.code(), Some(ErrorCode::NotFound));

    let tail = client
        .call::<m::LogTail>(LogTailParams {
            lines: 2,
            level: Some(LogLevel::Warn),
        })
        .await
        .unwrap();
    assert_eq!(tail.lines.len(), 2);
    assert_eq!(tail.lines[1].message, "panicked\nbacktrace line");
    let perf = client
        .call::<m::PerfSample>(PerfParams::default())
        .await
        .unwrap();
    assert_eq!(perf.frames.count, 4);
    assert_eq!(perf.lists["sidebar.rows"], 4096);

    client.call::<m::AppQuit>(Empty {}).await.unwrap();
    assert!(mock.quit.load(Ordering::SeqCst));
    server.shutdown().await;
}

#[tokio::test]
async fn a_connection_must_authenticate_first() {
    let (server, mock, _directory) = start().await;
    let mut connection = raw(&server).await;
    connection
        .send(&Request::new(1, "app.info", Value::Null))
        .await
        .unwrap();
    let refused = response(&mut connection).await;
    assert_eq!(refused.id, Some(RequestId::Number(1)));
    assert_eq!(refused.error.unwrap().code, ErrorCode::Unauthorized);
    closes(&mut connection).await;
    assert!(mock.calls_of("app.info").is_empty());
}

#[tokio::test]
async fn a_wrong_or_missing_token_is_refused_and_the_connection_closed() {
    let (server, _mock, _directory) = start().await;
    let wrong = Client::connect_endpoint(server.endpoint(), "not-the-token").await;
    assert_eq!(
        wrong.err().and_then(|error| error.code()),
        Some(ErrorCode::Unauthorized)
    );

    let mut connection = raw(&server).await;
    connection
        .send_line(&auth_line("not-the-token"))
        .await
        .unwrap();
    assert_eq!(
        response(&mut connection).await.error.unwrap().code,
        ErrorCode::Unauthorized
    );
    closes(&mut connection).await;

    let mut connection = raw(&server).await;
    connection
        .send_line(r#"{"id": 1, "method": "auth", "params": {"protocol": 1}}"#)
        .await
        .unwrap();
    assert_eq!(
        response(&mut connection).await.error.unwrap().code,
        ErrorCode::Unauthorized
    );
    closes(&mut connection).await;

    let mut connection = raw(&server).await;
    let token = &server.discovery().token;
    connection
        .send_line(
            &json!({"id": 1, "method": "auth", "params": {"token": token, "protocol": 99}})
                .to_string(),
        )
        .await
        .unwrap();
    assert_eq!(
        response(&mut connection).await.error.unwrap().code,
        ErrorCode::Unsupported
    );
    closes(&mut connection).await;
}

#[tokio::test]
async fn the_client_checks_the_process_the_discovery_file_names() {
    let (server, _mock, _directory) = start().await;
    let mut forged = server.discovery().clone();
    forged.pid += 1;
    let refused = Client::connect(&forged).await.err().unwrap();
    assert!(matches!(refused, ClientError::Connect(_)), "{refused}");
}

#[tokio::test]
async fn malformed_and_unknown_requests_keep_the_connection_open() {
    let (server, _mock, _directory) = start().await;
    let mut connection = raw(&server).await;
    connection
        .send_line(&auth_line(&server.discovery().token))
        .await
        .unwrap();
    assert!(response(&mut connection).await.error.is_none());

    connection.send_line("{not json").await.unwrap();
    let malformed = response(&mut connection).await;
    assert_eq!(malformed.id, None);
    assert_eq!(malformed.error.unwrap().code, ErrorCode::InvalidRequest);

    connection.send_line(r#"{"id": 2}"#).await.unwrap();
    let shapeless = response(&mut connection).await;
    assert_eq!(shapeless.id, Some(RequestId::Number(2)));
    assert_eq!(shapeless.error.unwrap().code, ErrorCode::InvalidRequest);

    connection
        .send(&Request::new(3, "ui.levitate", Value::Null))
        .await
        .unwrap();
    assert_eq!(
        response(&mut connection).await.error.unwrap().code,
        ErrorCode::UnknownMethod
    );

    connection
        .send(&Request::new(
            4,
            "ui.get",
            json!({"id": "x", "bogus": true}),
        ))
        .await
        .unwrap();
    let error = response(&mut connection).await.error.unwrap();
    assert_eq!(error.code, ErrorCode::InvalidParams);
    assert!(error.message.contains("bogus"), "{}", error.message);

    connection
        .send(&Request::new(5, "auth", json!({})))
        .await
        .unwrap();
    assert_eq!(
        response(&mut connection).await.error.unwrap().code,
        ErrorCode::InvalidRequest
    );

    // Blank lines are skipped; text ids come back as given.
    connection.send_line("").await.unwrap();
    connection
        .send(&Request::new(
            RequestId::Text("last".into()),
            "app.info",
            Value::Null,
        ))
        .await
        .unwrap();
    let info = response(&mut connection).await;
    assert_eq!(info.id, Some(RequestId::Text("last".into())));
    assert_eq!(info.result.unwrap()["name"], "Test app");
}

#[tokio::test]
async fn a_request_over_the_limit_is_refused_and_closes_the_connection() {
    let (server, _mock, _directory) = start().await;
    let mut connection = raw(&server).await;
    connection
        .send_line(&auth_line(&server.discovery().token))
        .await
        .unwrap();
    assert!(response(&mut connection).await.error.is_none());
    let huge =
        json!({"id": 2, "method": "ui.type", "params": {"text": "x".repeat(MAX_REQUEST_BYTES)}});
    // The server may stop reading before the whole line is written.
    let _ = connection.send_line(&huge.to_string()).await;
    let refused = response(&mut connection).await;
    assert_eq!(refused.error.unwrap().code, ErrorCode::RequestTooLarge);
    closes(&mut connection).await;

    let mut client = client(&server).await;
    let too_large = client
        .call::<m::UiType>(TypeParams {
            window: None,
            text: "x".repeat(MAX_REQUEST_BYTES),
            id: None,
        })
        .await
        .unwrap_err();
    assert_eq!(too_large.code(), Some(ErrorCode::RequestTooLarge));
}

#[tokio::test]
async fn many_clients_work_at_once() {
    let (server, mock, _directory) = start().await;
    let discovery = server.discovery().clone();
    let mut tasks = Vec::new();
    for index in 0..16 {
        let discovery = discovery.clone();
        tasks.push(tokio::spawn(async move {
            let mut client = Client::connect(&discovery).await.unwrap();
            for round in 0..10 {
                client
                    .call::<m::UiType>(TypeParams {
                        window: None,
                        text: format!("{index}-{round}"),
                        id: None,
                    })
                    .await
                    .unwrap();
                let node = client
                    .call::<m::UiGet>(GetParams {
                        window: None,
                        id: "pane.1".into(),
                    })
                    .await
                    .unwrap();
                assert_eq!(node.id, "pane.1");
            }
        }));
    }
    for task in tasks {
        task.await.unwrap();
    }
    assert_eq!(mock.calls_of("ui.type").len(), 160);
}

#[tokio::test]
async fn too_many_connections_are_refused_as_busy() {
    let (server, _mock, _directory) = start_with(|options| options.max_connections = 1).await;
    let mut first = client(&server).await;
    let second = Client::connect(server.discovery()).await;
    assert_eq!(
        second.err().and_then(|error| error.code()),
        Some(ErrorCode::Busy)
    );
    first.call::<m::AppInfo>(Empty {}).await.unwrap();
    drop(first);
    assert!(
        eventually_async(|| async { Client::connect(server.discovery()).await.is_ok() }).await,
        "a slot frees once the first client leaves"
    );
}

async fn eventually_async<F, Fut>(mut attempt: F) -> bool
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    for _ in 0..100 {
        if attempt().await {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    false
}

#[tokio::test]
async fn a_large_response_arrives_whole() {
    let (server, mock, _directory) = start().await;
    mock.screenshot_bytes
        .store(12 * 1024 * 1024, Ordering::SeqCst);
    let mut client = client(&server).await;
    let shot = client
        .call::<m::UiScreenshot>(ScreenshotParams::default())
        .await
        .unwrap();
    assert_eq!(shot.png.len(), 12 * 1024 * 1024);
    assert!(shot.png.starts_with(&PNG_SIGNATURE));
    assert!(
        shot.png[8..]
            .iter()
            .enumerate()
            .all(|(index, byte)| *byte == (index % 251) as u8)
    );
    // The connection still works afterwards.
    client.call::<m::AppInfo>(Empty {}).await.unwrap();
}

#[tokio::test]
async fn a_subscription_streams_its_events_then_ends() {
    let (server, mock, _directory) = start().await;
    let mut client = client(&server).await;
    let subscription = client.subscribe(SubscribeParams::default()).await.unwrap();
    let mut received = Vec::new();
    loop {
        match client.next_event().await.unwrap().unwrap() {
            SubscriptionMessage::Event {
                subscription: id,
                event,
            } => {
                assert_eq!(id, subscription);
                received.push(event);
            }
            SubscriptionMessage::End {
                subscription: id,
                reason,
            } => {
                assert_eq!(id, subscription);
                assert!(reason.contains("ended"), "{reason}");
                break;
            }
        }
    }
    assert_eq!(received, *mock.events.lock().unwrap());

    // Topics filter what is forwarded.
    let only_notices = client
        .subscribe(SubscribeParams {
            topics: vec![Topic::Notice],
        })
        .await
        .unwrap();
    assert_ne!(only_notices, subscription);
    let first = client.next_event().await.unwrap().unwrap();
    assert!(matches!(
        first,
        SubscriptionMessage::Event {
            event: Event::Notice { .. },
            ..
        }
    ));
    assert!(matches!(
        client.next_event().await.unwrap().unwrap(),
        SubscriptionMessage::End { .. }
    ));

    // Requests still work on the connection, with events arriving in between.
    client.call::<m::AppInfo>(Empty {}).await.unwrap();
}

#[tokio::test]
async fn unsubscribing_or_leaving_stops_the_stream_in_the_app() {
    let (server, mock, _directory) = start().await;
    *mock.streaming.lock().unwrap() = Streaming::ThenHold;
    let mut client = client(&server).await;
    let subscription = client.subscribe(SubscribeParams::default()).await.unwrap();
    for _ in 0..3 {
        assert!(matches!(
            client.next_event().await.unwrap().unwrap(),
            SubscriptionMessage::Event { .. }
        ));
    }
    client.unsubscribe(subscription).await.unwrap();
    assert_eq!(
        client.next_event().await.unwrap().unwrap(),
        SubscriptionMessage::End {
            subscription,
            reason: "unsubscribed".into()
        }
    );
    assert!(eventually(|| mock.closed_streams.load(Ordering::SeqCst) == 1).await);
    let again = client.unsubscribe(subscription).await.unwrap_err();
    assert_eq!(again.code(), Some(ErrorCode::NotFound));

    client.subscribe(SubscribeParams::default()).await.unwrap();
    drop(client);
    assert!(
        eventually(|| mock.closed_streams.load(Ordering::SeqCst) == 2).await,
        "the app learns that the client left"
    );
}

#[tokio::test]
async fn requests_on_one_connection_are_answered_in_order() {
    let (server, mock, _directory) = start().await;
    let mut connection = raw(&server).await;
    connection
        .send_line(&auth_line(&server.discovery().token))
        .await
        .unwrap();
    assert!(response(&mut connection).await.error.is_none());
    // The wait takes its whole timeout; the requests after it wait for it.
    let wait = json!({"until": {"kind": "exists", "id": "never"}, "timeout_ms": 300});
    let mut lines = String::new();
    for request in [
        Request::new(1, "ui.wait", wait),
        Request::new(2, "ui.type", json!({"text": "after the wait"})),
        Request::new(3, "app.info", Value::Null),
    ] {
        lines.push_str(&control::protocol::encode_line(&request));
    }
    let started = Instant::now();
    connection.send_line(&lines).await.unwrap();
    let ids: Vec<_> = [
        response(&mut connection).await,
        response(&mut connection).await,
        response(&mut connection).await,
    ]
    .into_iter()
    .map(|response| response.id.unwrap())
    .collect();
    assert_eq!(ids, [1.into(), 2.into(), 3.into()]);
    assert!(started.elapsed() >= Duration::from_millis(250));
    assert_eq!(mock.calls_of("ui.type").len(), 1);
}

#[tokio::test]
async fn ui_wait_returns_once_its_condition_holds_and_times_out_otherwise() {
    let (server, mock, _directory) = start().await;
    let mut client = client(&server).await;
    let tree_mock = mock.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(200)).await;
        tree_mock.tree.lock().unwrap().nodes.push(node(
            "notice.saved",
            Role::Notice,
            "Saved",
            None,
            0,
            300.,
        ));
    });
    let appeared = client
        .call::<m::UiWait>(WaitParams::new(Predicate::Exists {
            id: "notice.saved".into(),
        }))
        .await
        .unwrap();
    assert!(appeared.elapsed_ms >= 150, "{appeared:?}");
    assert_eq!(appeared.node.unwrap().label, "Saved");

    let mut never = WaitParams::new(Predicate::Text {
        id: "notice.saved".into(),
        contains: "Failed".into(),
    });
    never.timeout_ms = 200;
    let started = Instant::now();
    let timed_out = client.call::<m::UiWait>(never).await.unwrap_err();
    assert!(started.elapsed() >= Duration::from_millis(200));
    let ClientError::Remote(error) = timed_out else {
        panic!("{timed_out}")
    };
    assert_eq!(error.code, ErrorCode::Timeout);
    let data = *error.data.unwrap();
    assert_eq!(data["observed"]["node"]["label"], "Saved");
    assert_eq!(data["until"]["kind"], "text");

    let state_mock = mock.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(100)).await;
        state_mock.state.lock().unwrap()["connection"]["status"] = json!("offline");
    });
    let offline = client
        .call::<m::UiWait>(WaitParams::new(Predicate::AppState {
            path: "connection.status".into(),
            equals: json!("offline"),
        }))
        .await
        .unwrap();
    assert_eq!(offline.value, Some(json!("offline")));

    let mut too_long = WaitParams::new(Predicate::Exists { id: "x".into() });
    too_long.timeout_ms = control::MAX_WAIT_MS + 1;
    assert_eq!(
        client.call::<m::UiWait>(too_long).await.unwrap_err().code(),
        Some(ErrorCode::InvalidParams)
    );
}

#[tokio::test]
async fn the_discovery_file_is_written_while_running_and_removed_on_shutdown() {
    let (server, _mock, _directory) = start().await;
    let file = server.discovery_path();
    let written = Discovery::read(server.directory()).unwrap();
    assert_eq!(&written, server.discovery());
    assert_eq!(written.pid, std::process::id());
    assert_eq!(written.app_version, "9.9.9");
    assert_eq!(written.token.len(), 64);
    #[cfg(windows)]
    assert!(written.endpoint.starts_with(r"\\.\pipe\"));
    let endpoint = written.endpoint.clone();
    server.shutdown().await;
    assert!(!file.exists(), "the discovery file is removed");
    let after = Client::connect(&written).await;
    assert!(
        matches!(after, Err(ClientError::Connect(_))),
        "nothing listens on {endpoint} any more"
    );

    // Dropping the server cleans up the same way.
    let (server, _mock, _directory) = start().await;
    let file = server.discovery_path();
    assert!(file.exists());
    drop(server);
    assert!(!file.exists());
}

#[tokio::test]
async fn a_live_instance_keeps_its_profile_and_a_stale_file_is_replaced() {
    let (server, _mock, directory) = start().await;
    let profile = server.directory().to_path_buf();
    let second = Server::start(Mock::new(&profile), ServerOptions::new(&profile, "1")).await;
    assert!(
        matches!(second, Err(StartError::InUse { .. })),
        "{:?}",
        second.err()
    );
    let stale = server.discovery().clone();
    server.shutdown().await;

    // A crashed instance leaves its file behind.
    std::fs::write(
        Discovery::path(&profile),
        serde_json::to_string(&stale).unwrap(),
    )
    .unwrap();
    let replacement = Server::start(Mock::new(&profile), ServerOptions::new(&profile, "2"))
        .await
        .unwrap();
    assert_eq!(Discovery::read(&profile).unwrap().app_version, "2");
    replacement.shutdown().await;
    drop(directory);
}

#[tokio::test]
async fn shutdown_closes_the_open_connections() {
    let (server, _mock, _directory) = start().await;
    let mut client = client(&server).await;
    client.call::<m::AppInfo>(Empty {}).await.unwrap();
    server.shutdown().await;
    let after = client.call::<m::AppInfo>(Empty {}).await;
    assert!(
        matches!(after, Err(ClientError::Closed | ClientError::Io(_))),
        "{:?}",
        after.err()
    );
}
