//! The `appctl` binary against an in-process server, and `launch` against
//! the `stub_app` example.

mod common;

use common::{PNG_SIGNATURE, start};
use control::{Discovery, Server};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

impl std::fmt::Debug for Run {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "exit {}\n--- stdout\n{}\n--- stderr\n{}",
            self.code, self.stdout, self.stderr
        )
    }
}

/// Runs `appctl` without the caller's profile or token variables, so a test
/// can never reach the owner's own instance.
async fn appctl_with(args: &[&str], stdin: Option<&[u8]>) -> Run {
    let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_appctl"));
    command
        .args(args)
        .env_remove("LEVELSMITH_PROFILE_DIR")
        .env_remove("LEVELSMITH_CONTROL_TOKEN")
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = command.spawn().expect("appctl starts");
    if let Some(input) = stdin {
        let mut pipe = child.stdin.take().unwrap();
        pipe.write_all(input).await.unwrap();
        drop(pipe);
    }
    let output = tokio::time::timeout(Duration::from_secs(60), child.wait_with_output())
        .await
        .expect("appctl finishes")
        .unwrap();
    Run {
        code: output.status.code().expect("an exit code"),
        stdout: String::from_utf8(output.stdout).expect("UTF-8 output"),
        stderr: String::from_utf8(output.stderr).expect("UTF-8 errors"),
    }
}

async fn appctl(args: &[&str]) -> Run {
    appctl_with(args, None).await
}

fn profile(server: &Server) -> String {
    server.directory().to_str().unwrap().to_string()
}

#[track_caller]
fn assert_exit(run: &Run, code: i32) {
    assert_eq!(run.code, code, "{run:?}");
}

#[tokio::test]
async fn info_reads_as_text_and_as_json() {
    let (server, _mock, _directory) = start().await;
    let profile = profile(&server);
    let run = appctl(&["--profile", &profile, "info"]).await;
    assert_exit(&run, 0);
    assert!(
        run.stdout.starts_with("Test app 9.9.9 (process "),
        "{run:?}"
    );
    assert!(
        run.stdout.contains(&format!("profile: {profile}")),
        "{run:?}"
    );

    let run = appctl(&["--profile", &profile, "app.info", "--json"]).await;
    assert_exit(&run, 0);
    let info: Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(info["name"], "Test app");
    assert_eq!(info["pid"], std::process::id());

    // The endpoint and token can be given instead of a profile.
    let discovery = server.discovery();
    let run = appctl(&[
        "--endpoint",
        &discovery.endpoint,
        "--token",
        &discovery.token,
        "info",
    ])
    .await;
    assert_exit(&run, 0);
}

#[tokio::test]
async fn pointer_and_keyboard_commands_reach_the_app() {
    let (server, mock, _directory) = start().await;
    let profile = profile(&server);
    let run = appctl(&[
        "--profile",
        &profile,
        "click",
        "sidebar.search",
        "--count",
        "2",
    ])
    .await;
    assert_exit(&run, 0);
    assert_eq!(run.stdout.trim(), "at 100,20 on sidebar.search");
    assert_eq!(
        mock.calls_of("ui.click"),
        [json!({"target": {"id": "sidebar.search"}, "count": 2})]
    );

    let run = appctl(&["--profile", &profile, "key", "ctrl-k", "escape"]).await;
    assert_exit(&run, 0);
    assert_eq!(run.stdout.trim(), "ok");
    assert_eq!(
        mock.calls_of("ui.key"),
        [json!({"keys": ["ctrl-k", "escape"]})]
    );

    let run = appctl(&["--profile", &profile, "drag", "sidebar.search", "@5,110"]).await;
    assert_exit(&run, 0);
    assert_eq!(
        run.stdout.trim(),
        "from at 100,20 on sidebar.search to at 5,110 on pane.1"
    );

    let run = appctl(&["--profile", &profile, "scroll", "pane.1", "--dy", "-120"]).await;
    assert_exit(&run, 0);
    assert_eq!(mock.calls_of("ui.scroll")[0]["dy"], -120.0);

    let run = appctl(&["--profile", &profile, "type", "dé à ça"]).await;
    assert_exit(&run, 0);
    assert_eq!(mock.calls_of("ui.type")[0]["text"], "dé à ça");
}

#[tokio::test]
async fn type_reads_standard_input_with_accents_and_line_breaks() {
    let (server, mock, _directory) = start().await;
    let profile = profile(&server);
    let text = "héllo, ça va ?\nsecond line\n\nfourth line\n";
    let run = appctl_with(
        &[
            "--profile",
            &profile,
            "type",
            "--stdin",
            "--into",
            "pane.1.composer.input",
        ],
        Some(text.as_bytes()),
    )
    .await;
    assert_exit(&run, 0);
    // One trailing line break is dropped, as `$(...)` does; the others stay.
    assert_eq!(
        mock.calls_of("ui.type"),
        [
            json!({"text": "héllo, ça va ?\nsecond line\n\nfourth line", "id": "pane.1.composer.input"})
        ]
    );
}

#[tokio::test]
async fn app_errors_exit_with_one_and_say_why() {
    let (server, _mock, _directory) = start().await;
    let profile = profile(&server);
    let run = appctl(&["--profile", &profile, "get", "missing"]).await;
    assert_exit(&run, 1);
    assert!(run.stderr.contains("not_found"), "{run:?}");
    assert!(run.stdout.is_empty());

    let run = appctl(&["--profile", &profile, "--json", "get", "missing"]).await;
    assert_exit(&run, 1);
    let error: Value = serde_json::from_str(run.stderr.trim()).unwrap();
    assert_eq!(error["error"]["code"], "not_found");
    assert_eq!(error["exit"], 1);

    let run = appctl(&["--profile", &profile, "run", "chat.new"]).await;
    assert_exit(&run, 1);
    assert!(run.stderr.contains("disabled"), "{run:?}");

    let run = appctl(&["--profile", &profile, "click", "sidebar.nothing"]).await;
    assert_exit(&run, 1);
}

#[tokio::test]
async fn waits_succeed_or_exit_with_four() {
    let (server, _mock, _directory) = start().await;
    let profile = profile(&server);
    let run = appctl(&[
        "--profile",
        &profile,
        "wait",
        "sidebar.row.s1",
        "--state",
        "selected",
    ])
    .await;
    assert_exit(&run, 0);
    assert!(run.stdout.starts_with("ok after "), "{run:?}");

    let run = appctl(&["--profile", &profile, "wait", "never", "--timeout", "200"]).await;
    assert_exit(&run, 4);
    assert!(run.stderr.contains("timeout"), "{run:?}");

    let run = appctl(&[
        "--profile",
        &profile,
        "wait",
        "--path",
        "connection.status",
        "--equals",
        "connected",
    ])
    .await;
    assert_exit(&run, 0);
}

#[tokio::test]
async fn usage_errors_exit_with_two() {
    let (server, _mock, _directory) = start().await;
    let profile = profile(&server);
    assert_exit(&appctl(&["--profile", &profile, "click"]).await, 2);
    assert_exit(&appctl(&["--profile", &profile, "key", "hyper-k"]).await, 2);
    assert_exit(&appctl(&["--profile", &profile, "frobnicate"]).await, 2);
    // Parameters the app rejects are a usage error too.
    let run = appctl(&["--profile", &profile, "call", "ui.get", r#"{"bogus": 1}"#]).await;
    assert_exit(&run, 2);
    assert!(run.stderr.contains("invalid_params"), "{run:?}");
    let run = appctl(&["--profile", &profile, "call", "ui.levitate"]).await;
    assert_exit(&run, 2);
    assert_exit(&appctl(&["--endpoint", "somewhere", "info"]).await, 2);
    let help = appctl(&["--help"]).await;
    assert_exit(&help, 0);
    assert!(help.stdout.contains("Exit codes"));
}

#[tokio::test]
async fn no_instance_or_a_wrong_token_exits_with_three() {
    let directory = tempfile::tempdir().unwrap();
    let empty = directory.path().to_str().unwrap();
    let run = appctl(&["--profile", empty, "info"]).await;
    assert_exit(&run, 3);
    assert!(run.stderr.contains("appctl launch"), "{run:?}");

    let (server, _mock, _directory) = start().await;
    let run = appctl(&["--endpoint", server.endpoint(), "--token", "wrong", "info"]).await;
    assert_exit(&run, 3);
    assert!(run.stderr.contains("unauthorized"), "{run:?}");

    let profile = profile(&server);
    server.shutdown().await;
    assert_exit(&appctl(&["--profile", &profile, "info"]).await, 3);
}

#[tokio::test]
async fn screenshot_writes_the_png() {
    let (server, mock, directory) = start().await;
    mock.screenshot_bytes.store(300_000, Ordering::SeqCst);
    let profile = profile(&server);
    let out = directory.path().join("shots").join("pane.png");
    let run = appctl(&[
        "--profile",
        &profile,
        "screenshot",
        "--out",
        out.to_str().unwrap(),
        "--id",
        "pane.1",
    ])
    .await;
    assert_exit(&run, 0);
    assert!(run.stdout.starts_with("wrote "), "{run:?}");
    let png = std::fs::read(&out).unwrap();
    assert_eq!(png.len(), 300_000);
    assert!(png.starts_with(&PNG_SIGNATURE));
    assert_eq!(mock.calls_of("ui.screenshot"), [json!({"id": "pane.1"})]);
}

#[tokio::test]
async fn events_print_one_line_each_until_the_count_or_the_end() {
    let (server, _mock, _directory) = start().await;
    let profile = profile(&server);
    let run = appctl(&["--profile", &profile, "--json", "events", "--count", "2"]).await;
    assert_exit(&run, 0);
    let lines: Vec<Value> = run
        .stdout
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["topic"], "notice");
    assert_eq!(lines[1]["topic"], "log");

    let run = appctl(&["--profile", &profile, "events"]).await;
    assert_exit(&run, 0);
    assert_eq!(run.stdout.lines().count(), 3, "{run:?}");
    assert!(run.stdout.starts_with("notice  info  Saved"), "{run:?}");
    assert!(run.stderr.contains("ended"), "{run:?}");
}

#[tokio::test]
async fn reading_commands_print_readable_text() {
    let (server, _mock, _directory) = start().await;
    let profile = profile(&server);
    let run = appctl(&["--profile", &profile, "state", "connection.status"]).await;
    assert_exit(&run, 0);
    assert_eq!(run.stdout, "connected\n");

    let run = appctl(&["--profile", &profile, "tree", "--state", "selected"]).await;
    assert_exit(&run, 0);
    let lines: Vec<_> = run.stdout.lines().collect();
    assert_eq!(lines.len(), 2, "{run:?}");
    assert!(lines[0].starts_with("region sidebar \"Chats\""));
    assert!(lines[1].starts_with("  row sidebar.row.s1 \"Fix the build\" [selected]"));

    let run = appctl(&["--profile", &profile, "--json", "find", "--role", "row"]).await;
    assert_exit(&run, 0);
    let found: Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(found["nodes"][0]["id"], "sidebar.row.s1");

    let run = appctl(&["--profile", &profile, "commands"]).await;
    assert_exit(&run, 0);
    assert!(run.stdout.contains("split.toggle"), "{run:?}");
    assert!(
        run.stdout.contains("(disabled: There is no project"),
        "{run:?}"
    );

    let run = appctl(&["--profile", &profile, "logs", "-n", "1"]).await;
    assert_exit(&run, 0);
    assert!(run.stdout.contains("ERROR desktop: panicked"), "{run:?}");

    for args in [
        &["paths"][..],
        &["windows"],
        &["perf"],
        &["scheme"],
        &["window.resize", "800", "600"],
    ] {
        let mut full = vec!["--profile", profile.as_str()];
        full.extend_from_slice(args);
        assert_exit(&appctl(&full).await, 0);
    }
}

fn stub_app() -> PathBuf {
    let path = Path::new(env!("CARGO_BIN_EXE_appctl"))
        .parent()
        .unwrap()
        .join("examples")
        .join(format!("stub_app{}", std::env::consts::EXE_SUFFIX));
    assert!(
        path.is_file(),
        "{} is missing: `cargo test` builds the examples",
        path.display()
    );
    path
}

/// Stops a launched process if a test fails before it quits.
struct Launched(u32);

impl Drop for Launched {
    fn drop(&mut self) {
        let pid = self.0.to_string();
        let _ = if cfg!(windows) {
            std::process::Command::new("taskkill")
                .args(["/PID", &pid, "/F"])
                .output()
        } else {
            std::process::Command::new("kill")
                .args(["-9", &pid])
                .output()
        };
    }
}

#[tokio::test]
async fn launch_starts_an_isolated_instance_and_quit_stops_it() {
    let directory = tempfile::tempdir().unwrap();
    let profile = directory.path().join("isolated");
    let profile_text = profile.to_str().unwrap();
    let stub = stub_app();
    let launch = [
        "launch",
        "--profile",
        profile_text,
        "--exe",
        stub.to_str().unwrap(),
        "--agent-url",
        "http://127.0.0.1:9",
        "--agent-token",
        "secret",
        "--background",
        "--timeout",
        "20000",
    ];
    let mut with_json = launch.to_vec();
    with_json.push("--json");
    let run = appctl(&with_json).await;
    assert_exit(&run, 0);
    let launched: Value = serde_json::from_str(&run.stdout).unwrap();
    let _guard = Launched(launched["pid"].as_u64().unwrap() as u32);
    let discovery = Discovery::read(&profile).unwrap();
    assert_eq!(launched["endpoint"], discovery.endpoint);
    assert_eq!(launched["token"], discovery.token);
    assert_eq!(launched["pid"], discovery.pid);

    let run = appctl(&["--profile", profile_text, "--json", "state", "launch"]).await;
    assert_exit(&run, 0);
    let environment: Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(
        environment,
        json!({
            "profile": profile_text,
            "agent_url": "http://127.0.0.1:9",
            "agent_token": "secret",
            "background": "1"
        })
    );

    // One instance per profile.
    let again = appctl(&launch).await;
    assert_exit(&again, 1);
    assert!(again.stderr.contains("already runs"), "{again:?}");

    let run = appctl(&["--profile", profile_text, "quit"]).await;
    assert_exit(&run, 0);
    let control = Discovery::path(&profile);
    assert!(
        common::eventually(|| !control.exists()).await,
        "the instance removes its discovery file when it quits"
    );
    assert_exit(&appctl(&["--profile", profile_text, "info"]).await, 3);
}

#[tokio::test]
async fn launch_refuses_without_a_profile_or_an_executable_and_reports_an_early_exit() {
    let directory = tempfile::tempdir().unwrap();
    let profile = directory.path().join("p");
    let profile = profile.to_str().unwrap();
    let run = appctl(&["launch", "--exe", env!("CARGO_BIN_EXE_appctl")]).await;
    assert_exit(&run, 2);
    assert!(run.stderr.contains("--profile"), "{run:?}");

    let missing = directory.path().join("no-such-app.exe");
    let run = appctl(&[
        "launch",
        "--profile",
        profile,
        "--exe",
        missing.to_str().unwrap(),
    ])
    .await;
    assert_exit(&run, 2);

    // appctl itself, started without arguments, exits at once with a usage error.
    let run = appctl(&[
        "launch",
        "--profile",
        profile,
        "--exe",
        env!("CARGO_BIN_EXE_appctl"),
    ])
    .await;
    assert_exit(&run, 1);
    assert!(run.stderr.contains("exited"), "{run:?}");
}
