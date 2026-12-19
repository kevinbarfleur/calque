//! `appctl launch`: start an isolated instance and wait until it answers.

use crate::args::{Global, LaunchArgs};
use crate::{Exit, Failure};
use control::discovery::{
    AGENT_TOKEN_VARIABLE, AGENT_URL_VARIABLE, BACKGROUND_VARIABLE, PROFILE_VARIABLE,
};
use control::{Client, Discovery};
use serde_json::json;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The desktop executable beside this one, as a build or an install lays them out.
fn default_exe() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "desktop.exe"
    } else {
        "desktop"
    };
    Some(std::env::current_exe().ok()?.with_file_name(name))
}

pub async fn run(global: &Global, args: &LaunchArgs) -> Result<(), Failure> {
    let profile = global.profile.clone().ok_or_else(|| {
        Failure::new(
            Exit::Usage,
            format!(
                "launch starts an isolated instance: give it --profile <DIR> (or {PROFILE_VARIABLE})"
            ),
        )
    })?;
    let profile = std::path::absolute(&profile).unwrap_or(profile);
    let exe = args
        .exe
        .clone()
        .or_else(default_exe)
        .ok_or_else(|| Failure::new(Exit::Usage, "give the desktop executable with --exe"))?;
    if !exe.is_file() {
        return Err(Failure::new(
            Exit::Usage,
            format!(
                "no desktop executable at {}; give it with --exe",
                exe.display()
            ),
        ));
    }
    std::fs::create_dir_all(&profile).map_err(|error| {
        Failure::new(
            Exit::App,
            format!(
                "the profile {} could not be created: {error}",
                profile.display()
            ),
        )
    })?;

    // One instance per profile: a live one is reported, a stale file removed.
    if let Ok(existing) = Discovery::read(&profile) {
        if Client::connect(&existing).await.is_ok() {
            return Err(Failure::new(
                Exit::App,
                format!(
                    "an instance (process {}) already runs on {}",
                    existing.pid,
                    profile.display()
                ),
            ));
        }
        let _ = std::fs::remove_file(Discovery::path(&profile));
    }

    let mut command = Command::new(&exe);
    command
        .env(PROFILE_VARIABLE, &profile)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(url) = &args.agent_url {
        command.env(AGENT_URL_VARIABLE, url);
    }
    if let Some(token) = &args.agent_token {
        command.env(AGENT_TOKEN_VARIABLE, token);
    }
    if args.background {
        command.env(BACKGROUND_VARIABLE, "1");
    }
    detach(&mut command);
    let mut child = command.spawn().map_err(|error| {
        Failure::new(
            Exit::App,
            format!("{} could not be started: {error}", exe.display()),
        )
    })?;
    let pid = child.id();

    let deadline = Instant::now() + Duration::from_millis(args.timeout);
    let discovery = loop {
        if let Ok(Some(status)) = child.try_wait() {
            return Err(Failure::new(
                Exit::App,
                format!(
                    "the app exited ({status}) before it could be driven; see {}",
                    profile.join("logs").join("desktop.log").display()
                ),
            ));
        }
        if let Ok(discovery) = Discovery::read(&profile)
            && discovery.pid == pid
            && Client::connect(&discovery).await.is_ok()
        {
            break discovery;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            return Err(Failure::new(
                Exit::Timeout,
                format!(
                    "the app did not answer within {} ms, so it was stopped",
                    args.timeout
                ),
            ));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    };

    if global.json {
        println!(
            "{}",
            crate::output::pretty(&json!({
                "pid": discovery.pid,
                "profile": profile,
                "endpoint": discovery.endpoint,
                "token": discovery.token,
                "app_version": discovery.app_version,
                "protocol": discovery.protocol,
            }))
        );
    } else {
        println!(
            "Launched process {} on profile {}",
            discovery.pid,
            profile.display()
        );
        println!("endpoint: {}", discovery.endpoint);
        println!("token: {}", discovery.token);
        println!(
            "Drive it with: appctl --profile \"{}\" app.info",
            profile.display()
        );
    }
    Ok(())
}

/// Keeps the instance alive when this terminal closes or receives Ctrl+C,
/// and gives a console program no window of its own.
fn detach(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle as _;
        use std::os::windows::process::CommandExt as _;
        use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
        // Windows hands every inheritable handle to a child, so the app would
        // keep this process's output pipe open for its whole life, and a
        // script reading `appctl launch` would never see the output end.
        for handle in [
            std::io::stdin().as_raw_handle(),
            std::io::stdout().as_raw_handle(),
            std::io::stderr().as_raw_handle(),
        ] {
            if !handle.is_null() {
                // SAFETY: a standard handle of this process, or an invalid
                // one, for which the call fails harmlessly.
                unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
            }
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        command.process_group(0);
    }
}
