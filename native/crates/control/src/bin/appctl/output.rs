//! Readable output for people; `--json` prints the result as the app sent it.

use control::api::*;
use control::wire::{Conflict, Tree, TreeNode};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::fmt::Write as _;

pub fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("JSON values serialize")
}

fn decode<T: DeserializeOwned>(value: &Value) -> Option<T> {
    serde_json::from_value(value.clone()).ok()
}

/// The readable form of a method's result. A result that does not decode,
/// from a newer app, is printed as JSON.
pub fn render(method: &str, result: &Value) -> String {
    let readable = match method {
        "app.info" => decode::<AppInfo>(result).map(|info| {
            let mut text = format!(
                "{} {} (process {}, {}, protocol {})",
                info.name, info.version, info.pid, info.platform, info.protocol
            );
            if let Some(profile) = info.profile {
                let _ = write!(text, "\nprofile: {}", profile.display());
            }
            text
        }),
        "app.queue" => decode::<Queue>(result).map(|queue| {
            if queue.posted {
                "posted messages wait".into()
            } else {
                "no posted message waits".into()
            }
        }),
        "profile.paths" => decode::<ProfilePaths>(result).map(|paths| {
            let mut rows = vec![
                ("root".to_string(), paths.root),
                ("control".to_string(), paths.control),
            ];
            rows.extend(paths.files);
            let width = rows.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
            rows.iter()
                .map(|(name, path)| format!("{name:width$}  {}", path.display()))
                .collect::<Vec<_>>()
                .join("\n")
        }),
        "window.list" => decode::<WindowList>(result).map(|list| {
            if list.windows.is_empty() {
                "(no window)".into()
            } else {
                list.windows
                    .iter()
                    .map(window_line)
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }),
        "window.resize" | "window.move" => {
            decode::<WindowInfo>(result).map(|info| window_line(&info))
        }
        "window.scheme" => decode::<SchemeResult>(result).map(|result| result.scheme.to_string()),
        "ui.tree" => decode::<Tree>(result).map(|tree| tree_text(&tree)),
        "ui.find" => decode::<Found>(result).map(|found| {
            if found.nodes.is_empty() {
                "(no match)".into()
            } else {
                found
                    .nodes
                    .iter()
                    .map(node_line)
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }),
        "ui.get" => decode::<TreeNode>(result).map(|node| node_details(&node)),
        "ui.click" | "ui.hover" | "ui.press" | "ui.release" | "ui.scroll" | "ui.drop" => {
            decode::<Pointed>(result).map(|pointed| pointed_text(&pointed))
        }
        "ui.drag" => decode::<Dragged>(result).map(|dragged| {
            format!(
                "from {} to {}",
                pointed_text(&dragged.from),
                pointed_text(&dragged.to)
            )
        }),
        "ui.wait" => decode::<WaitResult>(result).map(|wait| {
            let mut text = format!("ok after {} ms", wait.elapsed_ms);
            if let Some(node) = &wait.node {
                let _ = write!(text, "\n{}", node_line(node));
            }
            if let Some(count) = wait.count {
                let _ = write!(text, "\n{count} matching nodes");
            }
            if let Some(value) = &wait.value {
                let _ = write!(text, "\n{}", scalar(value));
            }
            text
        }),
        "command.list" => decode::<CommandList>(result).map(|list| commands_text(&list)),
        "state.get" => Some(scalar(result)),
        "log.tail" => decode::<LogTail>(result).map(|tail| {
            tail.lines
                .iter()
                .map(log_line)
                .collect::<Vec<_>>()
                .join("\n")
        }),
        "perf.sample" => decode::<PerfSample>(result).map(|sample| perf_text(&sample)),
        _ if decode::<Empty>(result).is_some() => Some("ok".into()),
        _ => None,
    };
    readable.unwrap_or_else(|| pretty(result))
}

/// A string as is, anything else as JSON.
fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => pretty(other),
    }
}

fn window_line(info: &WindowInfo) -> String {
    let mut flags = vec![info.scheme.to_string()];
    for (set, name) in [
        (info.active, "active"),
        (info.maximized, "maximized"),
        (info.fullscreen, "fullscreen"),
    ] {
        if set {
            flags.push(name.into());
        }
    }
    format!(
        "{}  {:?}  {}x{} at {},{}  scale {}  {}",
        info.id,
        info.title,
        info.bounds.width,
        info.bounds.height,
        info.bounds.x,
        info.bounds.y,
        info.scale_factor,
        flags.join(", ")
    )
}

fn pointed_text(pointed: &Pointed) -> String {
    match &pointed.id {
        Some(id) => format!("at {},{} on {id}", pointed.x, pointed.y),
        None => format!("at {},{}", pointed.x, pointed.y),
    }
}

pub fn node_line(node: &TreeNode) -> String {
    let mut text = format!("{} {} {:?}", node.role, node.id, node.label);
    if let Some(value) = &node.value {
        let _ = write!(text, " value={value:?}");
    }
    if let Some(description) = &node.description {
        let _ = write!(text, " description={description:?}");
    }
    let flags: Vec<_> = node.states.set_flags().map(|flag| flag.name()).collect();
    if !flags.is_empty() {
        let _ = write!(text, " [{}]", flags.join(", "));
    }
    if let Some(command) = &node.command {
        let _ = write!(text, " command={command}");
    }
    let bounds = node.bounds;
    let _ = write!(
        text,
        " @{},{} {}x{}",
        bounds.x, bounds.y, bounds.width, bounds.height
    );
    text
}

fn node_details(node: &TreeNode) -> String {
    let mut lines = vec![
        format!("id: {}", node.id),
        format!("role: {}", node.role),
        format!("label: {:?}", node.label),
    ];
    if let Some(value) = &node.value {
        lines.push(format!("value: {value:?}"));
    }
    if let Some(description) = &node.description {
        lines.push(format!("description: {description:?}"));
    }
    let flags: Vec<_> = node.states.set_flags().map(|flag| flag.name()).collect();
    lines.push(format!("states: {}", flags.join(", ")));
    if let Some(command) = &node.command {
        lines.push(format!("command: {command}"));
    }
    let bounds = node.bounds;
    lines.push(format!(
        "bounds: {},{} {}x{}",
        bounds.x, bounds.y, bounds.width, bounds.height
    ));
    if let Some(parent) = &node.parent {
        lines.push(format!("parent: {parent}"));
    }
    lines.push(format!("depth: {}", node.depth));
    lines.join("\n")
}

fn tree_text(tree: &Tree) -> String {
    let base = tree.nodes.iter().map(|node| node.depth).min().unwrap_or(0);
    let mut lines: Vec<String> = tree
        .nodes
        .iter()
        .map(|node| format!("{}{}", "  ".repeat(node.depth - base), node_line(node)))
        .collect();
    if lines.is_empty() {
        lines.push("(empty)".into());
    }
    for conflict in &tree.conflicts {
        lines.push(match conflict {
            Conflict::DuplicateId { id, count } => {
                format!("conflict: {count} nodes share the id {id}")
            }
            Conflict::SharedElement { ids } => {
                format!("conflict: one element draws {}", ids.join(", "))
            }
        });
    }
    lines.join("\n")
}

fn commands_text(list: &CommandList) -> String {
    let id_width = list
        .commands
        .iter()
        .map(|command| command.id.len())
        .max()
        .unwrap_or(0);
    let title_width = list
        .commands
        .iter()
        .map(|command| command.title.len())
        .max()
        .unwrap_or(0);
    list.commands
        .iter()
        .map(|command| {
            let mut line = format!(
                "{:id_width$}  {:title_width$}  {}",
                command.id,
                command.title,
                command.hint.as_deref().unwrap_or("")
            );
            if !command.enabled {
                let _ = write!(
                    line,
                    "  (disabled: {})",
                    command.reason.as_deref().unwrap_or("no reason given")
                );
            }
            line.trim_end().to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn log_line(line: &LogLine) -> String {
    format!(
        "{} {:<5} {}: {}",
        line.time,
        line.level.name().to_uppercase(),
        line.target,
        line.message
    )
}

fn megabytes(bytes: Option<u64>) -> String {
    bytes.map_or("unknown".into(), |bytes| {
        format!("{:.1} MB", bytes as f64 / 1_048_576.)
    })
}

fn perf_text(sample: &PerfSample) -> String {
    let frames = sample.frames;
    let mut lines = vec![
        format!(
            "uptime {:.1} s, period {:.1} s",
            sample.uptime_ms as f64 / 1000.,
            sample.period_ms as f64 / 1000.
        ),
        format!(
            "frames {}: mean {:.2} ms, p50 {:.2}, p95 {:.2}, p99 {:.2}, max {:.2}",
            frames.count,
            frames.mean_ms,
            frames.p50_ms,
            frames.p95_ms,
            frames.p99_ms,
            frames.max_ms
        ),
        format!(
            "memory: resident {}, private {}",
            megabytes(sample.memory.resident_bytes),
            megabytes(sample.memory.private_bytes)
        ),
    ];
    for (name, size) in &sample.lists {
        lines.push(format!("list {name}: {size}"));
    }
    lines.join("\n")
}

/// One event as a line.
pub fn event_line(event: &Event) -> String {
    match event {
        Event::Tree { window } => format!("tree    window {window} changed"),
        Event::Notice { id, level, text } => {
            let level = serde_json::to_value(level)
                .ok()
                .map(|value| scalar(&value))
                .unwrap_or_default();
            match id {
                Some(id) => format!("notice  {level}  {text}  ({id})"),
                None => format!("notice  {level}  {text}"),
            }
        }
        Event::Agent {
            session,
            kind,
            data,
        } => {
            let mut line = format!("agent   {kind}");
            if let Some(session) = session {
                let _ = write!(line, "  {session}");
            }
            if !data.is_null() {
                let _ = write!(line, "  {data}");
            }
            line
        }
        Event::Command { id, args, refused } => {
            let mut line = format!("command {id}");
            for (name, value) in args {
                let _ = write!(line, "  {name}={}", scalar(value));
            }
            if let Some(reason) = refused {
                let _ = write!(line, "  refused: {reason}");
            }
            line
        }
        Event::Log(line) => format!("log     {}", log_line(line)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use control::wire::{Node, Rect, Role};
    use serde_json::json;

    fn node() -> TreeNode {
        let mut node = Node::new("sidebar.row.a", Role::Row, "Fix the build");
        node.value = Some("5m".into());
        node.states.selected = true;
        node.command = Some("chat.open".into());
        TreeNode {
            node,
            bounds: Rect {
                x: 0.,
                y: 20.,
                width: 100.,
                height: 30.,
            },
            parent: Some("sidebar".into()),
            depth: 1,
        }
    }

    #[test]
    fn a_node_reads_on_one_line() {
        assert_eq!(
            node_line(&node()),
            "row sidebar.row.a \"Fix the build\" value=\"5m\" [selected] command=chat.open @0,20 100x30"
        );
    }

    #[test]
    fn known_results_read_as_text_and_others_as_json() {
        assert_eq!(render("ui.focus", &json!({})), "ok");
        assert_eq!(render("state.get", &json!("connected")), "connected");
        assert_eq!(
            render("ui.click", &json!({"x": 1.0, "y": 2.0, "id": "a"})),
            "at 1,2 on a"
        );
        assert_eq!(render("ui.find", &json!({"nodes": []})), "(no match)");
        let tree = json!({"nodes": [serde_json::to_value(node()).unwrap()], "conflicts": [{"kind": "duplicate-id", "id": "x", "count": 2}]});
        assert_eq!(
            render("ui.tree", &tree),
            format!("{}\nconflict: 2 nodes share the id x", node_line(&node()))
        );
        assert_eq!(render("future.method", &json!([1])), "[\n  1\n]");
    }

    #[test]
    fn events_read_as_one_line_each() {
        assert_eq!(
            event_line(&Event::Notice {
                id: None,
                level: NoticeLevel::Warning,
                text: "Offline".into()
            }),
            "notice  warning  Offline"
        );
        assert_eq!(
            event_line(&Event::Tree {
                window: WindowId(3)
            }),
            "tree    window 3 changed"
        );
        let mut args = serde_json::Map::new();
        args.insert("pane".into(), json!(2));
        assert_eq!(
            event_line(&Event::Command {
                id: "split.close".into(),
                args,
                refused: Some("The view is not split.".into()),
            }),
            "command split.close  pane=2  refused: The view is not split."
        );
    }
}
