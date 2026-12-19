//! What the control surface reads out of the application: its identity and
//! files, its state, its commands, its log and its frame times.

use super::windows::{self, in_window, shell_of};
use crate::commands::{Chord, Command, Invocation, Platform, Refusal};
use crate::profile::Profile;
use control::api::{
    AppInfo, CommandInfo, CommandList, CommandListParams, CommandParam, CommandRunParams,
    FrameStats, LogLine, LogTail, LogTailParams, PerfParams, PerfSample, ProfilePaths,
};
use control::{Error, ErrorCode, Outcome};
use gpui_kit::App;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub fn app_info(profile: Option<&Profile>) -> AppInfo {
    AppInfo::current(
        crate::branding::display_name(),
        env!("CARGO_PKG_VERSION"),
        profile.map(|profile| profile.root().to_path_buf()),
    )
}

pub fn profile_paths(profile: Option<&Profile>) -> Outcome<ProfilePaths> {
    let profile = profile
        .ok_or_else(|| Error::unsupported("this instance has no profile: it keeps no files"))?;
    let mut paths = ProfilePaths::new(profile.root())
        .file("log", profile.log())
        .file("window_state", profile.window_state());
    paths.control = profile.control();
    Ok(paths)
}

/// The application's state, in the shape `state.get` documents (see
/// `Shell::control_state`), with the windows and the settings added here.
pub fn state(cx: &mut App) -> Outcome<Value> {
    let open = windows::open(cx);
    let main = *open
        .first()
        .ok_or_else(|| windows::unavailable("no window is open yet"))?;
    let mut state = main
        .update(cx, |_, window, cx| {
            shell_of(window, cx).map(|shell| shell.read(cx).control_state(cx))
        })
        .ok()
        .flatten()
        .ok_or_else(|| windows::unavailable("the window is closing"))?;
    let mut list = Vec::new();
    for handle in open {
        if let Ok(info) = handle.update(cx, |_, window, cx| windows::info(window, cx)) {
            let mut entry = serde_json::to_value(info).unwrap_or(Value::Null);
            // What the window shows, as the opener knows it (`crate::windows`).
            if let Some(target) = crate::windows::target(handle, cx) {
                entry["kind"] = json!(target.kind.name());
                entry["item"] = json!(target.item.as_deref());
            }
            list.push(entry);
        }
    }
    state["windows"] = Value::Array(list);
    state["settings"] = crate::appearance::control_state(cx);
    Ok(state)
}

fn kebab(value: impl serde::Serialize) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// `command.list`: every command of the table, whether it can run now with
/// its default arguments, and why not. A command that needs an argument
/// cannot run without one, so it is listed as disabled with that reason.
pub fn command_list(cx: &mut App, params: CommandListParams) -> Outcome<CommandList> {
    let platform = Platform::current(cx);
    in_window(cx, params.window, |window, cx| {
        let facts = shell_of(window, cx)
            .map(|shell| shell.read(cx).facts(cx))
            .ok_or_else(|| windows::unavailable("the window shows no shell"))?;
        let mut commands = Vec::new();
        for &command in Command::ALL {
            let spec = command.spec();
            let required = spec.params.iter().find(|param| param.required);
            let verdict = match required {
                Some(param) => Err(format!("needs the argument `{}`", param.name)),
                None => Invocation::new(command)
                    .check(&facts)
                    .map_err(|refusal| refusal.to_string()),
            };
            if params.enabled_only && verdict.is_err() {
                continue;
            }
            commands.push(CommandInfo {
                id: spec.id.to_string(),
                title: spec.title.to_string(),
                keys: spec
                    .keys
                    .on(platform)
                    .iter()
                    .filter_map(|chord| Chord::parse(chord).ok())
                    .map(|chord| chord.binding(platform))
                    .collect(),
                hint: command.hint(platform),
                scope: kebab(spec.scope),
                params: spec
                    .params
                    .iter()
                    .map(|param| CommandParam {
                        name: param.name.to_string(),
                        kind: kebab(param.kind),
                        required: param.required,
                        about: param.about.to_string(),
                    })
                    .collect(),
                surfaces: spec
                    .surfaces
                    .iter()
                    .map(|surface| kebab(*surface))
                    .collect(),
                enabled: verdict.is_ok(),
                reason: verdict.err(),
            });
        }
        Ok(CommandList { commands })
    })
}

/// `command.run`: through `Shell::run`, the dispatch of clicks and chords.
pub fn command_run(cx: &mut App, params: CommandRunParams) -> Outcome<()> {
    in_window(cx, params.window, |window, cx| {
        let shell = shell_of(window, cx)
            .ok_or_else(|| windows::unavailable("the window shows no shell"))?;
        let ran = shell.update(cx, |shell, cx| {
            shell.run_by_id(&params.id, &params.args, window, cx)
        });
        ran.map_err(|refusal| match refusal {
            Refusal::Unknown(_) => {
                Error::not_found(format!("{refusal}; `appctl commands` lists them"))
            }
            Refusal::Arguments(problem) => Error::invalid_params(problem),
            Refusal::Disabled(reason) => Error::new(ErrorCode::Disabled, reason),
        })
    })
}

/// `log.tail`: the last records of the profile's log, oldest first.
pub fn log_tail(profile: Option<&Profile>, params: LogTailParams) -> Outcome<LogTail> {
    let profile = profile
        .ok_or_else(|| Error::unsupported("this instance has no profile: it keeps no log"))?;
    let text = match std::fs::read_to_string(profile.log()) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(Error::internal(format!(
                "the log could not be read: {error}"
            )));
        }
    };
    let mut lines: Vec<LogLine> = LogLine::parse_log(&text)
        .into_iter()
        .filter(|line| params.level.is_none_or(|level| line.level.at_least(level)))
        .collect();
    let skip = lines.len().saturating_sub(params.lines);
    lines.drain(..skip);
    Ok(LogTail { lines })
}

/// `perf.sample`: frame times of the window's measurement period, list
/// sizes from its shell, and the process's memory.
pub fn perf_sample(cx: &mut App, params: PerfParams) -> Outcome<PerfSample> {
    let handle = windows::find(cx, params.window)?;
    let (durations, period_ms, uptime_ms) = cx
        .default_global::<super::perf::Frames>()
        .sample(windows::window_id(handle), params.reset);
    let lists: BTreeMap<String, u64> = handle
        .update(cx, |_, window, cx| {
            shell_of(window, cx)
                .map(|shell| shell.read(cx).list_sizes(cx))
                .unwrap_or_default()
        })
        .unwrap_or_default();
    Ok(PerfSample {
        uptime_ms,
        period_ms,
        frames: FrameStats::from_durations(&durations),
        memory: super::perf::memory(),
        lists,
    })
}

#[cfg(test)]
mod tests {
    use super::log_tail;
    use crate::profile::Profile;
    use control::api::{LogLevel, LogTailParams};

    #[test]
    fn the_tail_reads_the_last_records_of_the_profile_log() {
        let directory = tempfile::tempdir().unwrap();
        let profile = Profile::new(directory.path());
        std::fs::create_dir_all(profile.log().parent().unwrap()).unwrap();
        std::fs::write(
            profile.log(),
            "2026-12-10T02:30:00.000Z INFO  desktop: first\n\
             2026-12-10T02:30:01.000Z WARN  desktop::shell: second\n\
             with a second line\n\
             2026-12-10T02:30:02.000Z ERROR desktop: third\n",
        )
        .unwrap();
        let all = log_tail(Some(&profile), LogTailParams::default()).unwrap();
        assert_eq!(all.lines.len(), 3);
        assert_eq!(all.lines[1].message, "second\nwith a second line");
        let last = log_tail(
            Some(&profile),
            LogTailParams {
                lines: 1,
                level: None,
            },
        )
        .unwrap();
        assert_eq!(last.lines[0].message, "third");
        let warnings = log_tail(
            Some(&profile),
            LogTailParams {
                lines: 10,
                level: Some(LogLevel::Warn),
            },
        )
        .unwrap();
        assert_eq!(
            warnings
                .lines
                .iter()
                .map(|line| line.target.as_str())
                .collect::<Vec<_>>(),
            ["desktop::shell", "desktop"]
        );
        assert!(log_tail(None, LogTailParams::default()).is_err());
    }
}
