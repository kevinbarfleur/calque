//! Each command line maps to the request the protocol defines.

use crate::args::{Action, Cli, Present};
use crate::{Exit, exit_for};
use clap::{CommandFactory, Parser};
use control::api::{SubscribeParams, Topic};
use control::{ClientError, Error, ErrorCode};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::PathBuf;

fn parse(argv: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("appctl").chain(argv.iter().copied()))
}

fn action(argv: &[&str]) -> Result<Action, String> {
    let cli = parse(argv).map_err(|error| error.to_string())?;
    cli.command
        .action(&cli.global, || Ok("typed from stdin".into()))
}

/// The method and parameters a command line sends.
#[track_caller]
fn request(argv: &[&str]) -> (String, Value) {
    match action(argv).unwrap_or_else(|error| panic!("{argv:?}: {error}")) {
        Action::Call { method, params, .. } => (method, params),
        other => panic!("{argv:?} is not a call: {other:?}"),
    }
}

#[track_caller]
fn assert_request(argv: &[&str], method: &str, params: Value) {
    assert_eq!(request(argv), (method.to_string(), params), "{argv:?}");
}

#[test]
fn every_method_has_a_subcommand_named_after_it() {
    let command = Cli::command();
    let names: HashSet<&str> = command
        .get_subcommands()
        .map(|subcommand| subcommand.get_name())
        .collect();
    for spec in control::methods::ALL {
        // Connection bookkeeping has no command of its own.
        if matches!(spec.name, "auth" | "events.unsubscribe") {
            continue;
        }
        assert!(names.contains(spec.name), "no subcommand `{}`", spec.name);
    }
    assert!(names.contains("launch") && names.contains("call"));
}

#[test]
fn app_profile_and_window_commands() {
    assert_request(&["info"], "app.info", json!({}));
    assert_request(&["app.info"], "app.info", json!({}));
    assert_request(&["quit"], "app.quit", json!({}));
    assert_request(&["queue"], "app.queue", json!({}));
    assert_request(&["paths"], "profile.paths", json!({}));
    assert_request(&["windows"], "window.list", json!({}));
    assert_request(&["window.focus"], "window.focus", json!({}));
    assert_request(
        &["--window", "2", "window.focus"],
        "window.focus",
        json!({"window": 2}),
    );
    assert_request(
        &["window.focus", "--window", "3"],
        "window.focus",
        json!({"window": 3}),
    );
    assert_request(
        &["window.resize", "800", "600"],
        "window.resize",
        json!({"width": 800.0, "height": 600.0}),
    );
    assert_request(
        &["window.move", "-10", "20"],
        "window.move",
        json!({"x": -10.0, "y": 20.0}),
    );
    assert_request(&["window.minimize"], "window.minimize", json!({}));
    assert_request(&["window.maximize"], "window.maximize", json!({}));
    assert_request(&["window.close"], "window.close", json!({}));
    assert_request(&["scheme"], "window.scheme", json!({}));
    assert_request(
        &["scheme", "light"],
        "window.scheme",
        json!({"scheme": "light"}),
    );
    assert!(action(&["scheme", "sepia"]).is_err());
}

#[test]
fn reading_commands() {
    assert_request(&["tree"], "ui.tree", json!({}));
    assert_request(
        &[
            "tree",
            "--root",
            "sidebar",
            "--role",
            "row",
            "--role",
            "icon-button",
            "--state",
            "selected",
            "--state",
            "clipped=false",
            "--text",
            "Fix",
            "--depth",
            "2",
            "--limit",
            "5",
        ],
        "ui.tree",
        json!({
            "root": "sidebar",
            "role": ["row", "icon-button"],
            "states": {"selected": true, "clipped": false},
            "text": "Fix",
            "max_depth": 2,
            "limit": 5
        }),
    );
    assert_request(
        &["find", "--prefix", "sidebar.row.", "--id", "x"],
        "ui.find",
        json!({"id_prefix": "sidebar.row.", "id": "x"}),
    );
    assert_request(&["get", "pane.1"], "ui.get", json!({"id": "pane.1"}));
    assert!(action(&["find", "--role", "widget"]).is_err());
    assert!(action(&["find", "--state", "sleepy"]).is_err());
}

#[test]
fn pointer_commands() {
    assert_request(
        &["click", "sidebar.search"],
        "ui.click",
        json!({"target": {"id": "sidebar.search"}}),
    );
    assert_request(
        &[
            "ui.click",
            "@10,20",
            "--button",
            "right",
            "--modifiers",
            "ctrl,shift",
            "--count",
            "2",
        ],
        "ui.click",
        json!({
            "target": {"point": {"x": 10.0, "y": 20.0}},
            "button": "right",
            "modifiers": {"control": true, "shift": true},
            "count": 2
        }),
    );
    assert_request(
        &["hover", "a", "--modifiers", "alt"],
        "ui.hover",
        json!({"target": {"id": "a"}, "modifiers": {"alt": true}}),
    );
    assert_request(&["press", "a"], "ui.press", json!({"target": {"id": "a"}}));
    assert_request(&["release"], "ui.release", json!({}));
    assert_request(
        &["release", "@1,2", "--button", "middle"],
        "ui.release",
        json!({"target": {"point": {"x": 1.0, "y": 2.0}}, "button": "middle"}),
    );
    assert_request(
        &["drag", "pane.splitter", "@500,300", "--steps", "4"],
        "ui.drag",
        json!({"from": {"id": "pane.splitter"}, "to": {"point": {"x": 500.0, "y": 300.0}}, "steps": 4}),
    );
    assert_request(
        &["scroll", "pane.1.transcript", "--dy", "-120"],
        "ui.scroll",
        json!({"target": {"id": "pane.1.transcript"}, "dx": 0.0, "dy": -120.0}),
    );
    assert_request(
        &[
            "scroll",
            "list",
            "--dy",
            "3",
            "--lines",
            "--modifiers",
            "shift",
        ],
        "ui.scroll",
        json!({"target": {"id": "list"}, "dx": 0.0, "dy": 3.0, "unit": "lines", "modifiers": {"shift": true}}),
    );
    assert_request(
        &["drop", "pane.1.composer", "C:/work/a.png", "C:/work/b.txt"],
        "ui.drop",
        json!({"target": {"id": "pane.1.composer"}, "paths": ["C:/work/a.png", "C:/work/b.txt"]}),
    );
    assert_request(
        &["drop", "pane.1.composer", "C:/work/a.png", "--hover"],
        "ui.drop",
        json!({"target": {"id": "pane.1.composer"}, "paths": ["C:/work/a.png"], "phase": "hover"}),
    );
    assert!(action(&["click", "@10"]).is_err());
    assert!(action(&["click", "a", "--modifiers", "hyper"]).is_err());
    assert!(action(&["click", "a", "--button", "fourth"]).is_err());
    // The mouse's fourth and fifth buttons, by what they do.
    assert_request(
        &["click", "a", "--button", "back"],
        "ui.click",
        json!({"target": {"id": "a"}, "button": "back"}),
    );
    assert_request(
        &["click", "a", "--button", "forward"],
        "ui.click",
        json!({"target": {"id": "a"}, "button": "forward"}),
    );
}

#[test]
fn keyboard_commands() {
    assert_request(
        &["focus", "pane.1.composer.input"],
        "ui.focus",
        json!({"id": "pane.1.composer.input"}),
    );
    assert_request(
        &["key", "ctrl-k", "escape", "shift-tab", "ctrl--"],
        "ui.key",
        json!({"keys": ["ctrl-k", "escape", "shift-tab", "ctrl--"]}),
    );
    assert!(action(&["key", "hyper-k"]).is_err());
    assert!(action(&["key"]).is_err());
    assert_request(
        &["type", "héllo, ça va ?"],
        "ui.type",
        json!({"text": "héllo, ça va ?"}),
    );
    assert_request(
        &["type", "--stdin", "--into", "pane.1.composer.input"],
        "ui.type",
        json!({"text": "typed from stdin", "id": "pane.1.composer.input"}),
    );
    assert_request(&["type", "-n"], "ui.type", json!({"text": "-n"}));
    assert!(action(&["type"]).is_err());
    assert!(action(&["type", "x", "--stdin"]).is_err());
}

#[test]
fn wait_conditions() {
    let wait = |until: Value| json!({"until": until, "timeout_ms": 5000, "interval_ms": 50});
    assert_request(
        &["wait", "pane.1"],
        "ui.wait",
        wait(json!({"kind": "exists", "id": "pane.1"})),
    );
    assert_request(
        &["ui.wait", "pane.1", "--exists"],
        "ui.wait",
        wait(json!({"kind": "exists", "id": "pane.1"})),
    );
    assert_request(
        &["wait", "menu.model", "--absent"],
        "ui.wait",
        wait(json!({"kind": "absent", "id": "menu.model"})),
    );
    assert_request(
        &["wait", "x", "--state", "focused"],
        "ui.wait",
        wait(json!({"kind": "state", "id": "x", "flag": "focused", "value": true})),
    );
    assert_request(
        &["wait", "x", "--state", "busy=false"],
        "ui.wait",
        wait(json!({"kind": "state", "id": "x", "flag": "busy", "value": false})),
    );
    assert_request(
        &["wait", "x", "--text", "Saved"],
        "ui.wait",
        wait(json!({"kind": "text", "id": "x", "contains": "Saved"})),
    );
    assert_request(
        &["wait", "x", "--value", "3"],
        "ui.wait",
        wait(json!({"kind": "value", "id": "x", "contains": "3"})),
    );
    assert_request(
        &["wait", "--matches", r#"{"role": ["row"]}"#, "--count", "3"],
        "ui.wait",
        wait(json!({"kind": "matches", "query": {"role": ["row"]}, "count": 3})),
    );
    assert_request(
        &[
            "wait",
            "--path",
            "connection.status",
            "--equals",
            "connected",
        ],
        "ui.wait",
        wait(json!({"kind": "app_state", "path": "connection.status", "equals": "connected"})),
    );
    assert_request(
        &["wait", "--path", "panes.0.hidden", "--equals", "3"],
        "ui.wait",
        wait(json!({"kind": "app_state", "path": "panes.0.hidden", "equals": 3})),
    );
    assert_request(
        &["wait", "x", "--timeout", "60000", "--interval", "200"],
        "ui.wait",
        json!({"until": {"kind": "exists", "id": "x"}, "timeout_ms": 60000, "interval_ms": 200}),
    );
    // The command line waits longer than the app, which answers `timeout` itself.
    match action(&["wait", "x", "--timeout", "60000"]).unwrap() {
        Action::Call { deadline_ms, .. } => assert_eq!(deadline_ms, Some(65_000)),
        other => panic!("{other:?}"),
    }
    match action(&["wait", "x"]).unwrap() {
        Action::Call { deadline_ms, .. } => assert_eq!(deadline_ms, Some(30_000)),
        other => panic!("{other:?}"),
    }
    assert!(action(&["wait"]).is_err());
    assert!(action(&["wait", "x", "--absent", "--text", "y"]).is_err());
    assert!(action(&["wait", "x", "--path", "p", "--equals", "1"]).is_err());
    assert!(action(&["wait", "--path", "p"]).is_err());
    assert!(action(&["wait", "--matches", "not json"]).is_err());
}

#[test]
fn capture_command_state_and_diagnostics_commands() {
    match action(&["screenshot", "--out", "shot.png", "--id", "pane.1"]).unwrap() {
        Action::Call {
            method,
            params,
            present,
            ..
        } => {
            assert_eq!(method, "ui.screenshot");
            assert_eq!(params, json!({"id": "pane.1"}));
            assert_eq!(
                present,
                Present::Screenshot {
                    out: PathBuf::from("shot.png")
                }
            );
        }
        other => panic!("{other:?}"),
    }
    assert!(action(&["screenshot"]).is_err(), "--out is required");
    assert_request(&["commands"], "command.list", json!({}));
    assert_request(
        &["command.list", "--enabled"],
        "command.list",
        json!({"enabled_only": true}),
    );
    assert_request(
        &["run", "chat.open", "--arg", "session=s1", "--arg", "pane=2"],
        "command.run",
        json!({"id": "chat.open", "args": {"session": "s1", "pane": "2"}}),
    );
    assert_request(
        &["run", "split.toggle"],
        "command.run",
        json!({"id": "split.toggle"}),
    );
    assert!(action(&["run", "x", "--arg", "novalue"]).is_err());
    assert_request(&["state"], "state.get", json!({}));
    assert_request(
        &["state", "panes.0"],
        "state.get",
        json!({"path": "panes.0"}),
    );
    assert_request(
        &["logs", "-n", "10", "--level", "warn"],
        "log.tail",
        json!({"lines": 10, "level": "warn"}),
    );
    assert_request(&["log.tail"], "log.tail", json!({"lines": 50}));
    assert_request(&["perf"], "perf.sample", json!({}));
    assert_request(
        &["perf.sample", "--reset"],
        "perf.sample",
        json!({"reset": true}),
    );
    assert_eq!(
        action(&[
            "events", "--topic", "notice", "--topic", "logs", "--count", "3", "--for", "1000"
        ])
        .unwrap(),
        Action::Subscribe {
            params: SubscribeParams {
                topics: vec![Topic::Notice, Topic::Log]
            },
            count: Some(3),
            duration_ms: Some(1000),
        }
    );
    assert!(action(&["events", "--topic", "weather"]).is_err());
}

#[test]
fn raw_calls_and_launch() {
    match action(&["call", "ui.get", r#"{"id": "x"}"#]).unwrap() {
        Action::Call {
            method,
            params,
            present,
            ..
        } => {
            assert_eq!((method.as_str(), params), ("ui.get", json!({"id": "x"})));
            assert_eq!(present, Present::Raw);
        }
        other => panic!("{other:?}"),
    }
    assert!(action(&["call", "ui.get", "{"]).is_err());
    match action(&[
        "launch",
        "--exe",
        "app.exe",
        "--agent-url",
        "http://127.0.0.1:1",
        "--agent-token",
        "secret",
        "--background",
        "--timeout",
        "5000",
    ])
    .unwrap()
    {
        Action::Launch(args) => {
            assert_eq!(args.exe, Some(PathBuf::from("app.exe")));
            assert_eq!(args.agent_url.as_deref(), Some("http://127.0.0.1:1"));
            assert_eq!(args.agent_token.as_deref(), Some("secret"));
            assert!(args.background);
            assert_eq!(args.timeout, 5000);
        }
        other => panic!("{other:?}"),
    }
    assert!(
        action(&["launch", "--agent-token", "secret"]).is_err(),
        "a token needs a url"
    );
}

#[test]
fn usage_errors_exit_with_two_and_help_with_zero() {
    let error = parse(&["click"]).unwrap_err();
    assert!(error.use_stderr());
    assert_eq!(error.exit_code(), Exit::Usage as i32);
    let help = parse(&["--help"]).unwrap_err();
    assert!(!help.use_stderr());
    assert!(help.to_string().contains("Exit codes"));
}

#[test]
fn errors_map_to_documented_exit_codes() {
    let remote = |code| ClientError::Remote(Error::new(code, "x"));
    assert_eq!(exit_for(&remote(ErrorCode::NotFound)), Exit::App);
    assert_eq!(exit_for(&remote(ErrorCode::Disabled)), Exit::App);
    assert_eq!(exit_for(&remote(ErrorCode::NotVisible)), Exit::App);
    assert_eq!(exit_for(&remote(ErrorCode::Internal)), Exit::App);
    assert_eq!(exit_for(&remote(ErrorCode::InvalidParams)), Exit::Usage);
    assert_eq!(exit_for(&remote(ErrorCode::UnknownMethod)), Exit::Usage);
    assert_eq!(exit_for(&remote(ErrorCode::Unauthorized)), Exit::Connection);
    assert_eq!(exit_for(&remote(ErrorCode::Timeout)), Exit::Timeout);
    assert_eq!(exit_for(&ClientError::Closed), Exit::Connection);
    assert_eq!(exit_for(&ClientError::Protocol("x".into())), Exit::App);
}
