# control

The local control surface of the desktop app: the protocol, a transport only the current user can reach, token authentication, the server loop, a client library, and the `appctl` command line.
Specified by doc-007 ("Control server", "Methods", "Command line", "Isolation").

The crate does not depend on GPUI.
The desktop app implements the [`Handler`](src/handler.rs) trait on its windows and starts a [`Server`](src/server.rs) on its profile directory; everything else lives here.

## Security model

- No network listener, ever.
- Windows: a named pipe `\\.\pipe\levelsmith-control-<pid>-<random>`.
  Its security descriptor is explicit: owned by the current user, with a protected DACL (nothing inherited) that allows the current user's SID alone and denies network logons.
  Remote clients are rejected (`PIPE_REJECT_REMOTE_CLIENTS`).
  The first instance is created with `FILE_FLAG_FIRST_PIPE_INSTANCE` under a random name, so no other process can have created it first.
- macOS and Linux: a Unix socket of mode 0600 inside a new directory of mode 0700 under the temporary directory (a socket path is limited to about 100 bytes, which a profile path can exceed).
  Both sides check the peer's user id.
- A random per-launch token (32 bytes from the operating system) authenticates every connection.
  The first request must be `auth` with that token; a missing or wrong token gets `unauthorized` and the connection closes.
  Tokens are compared in constant time.
- The discovery file `control.json` in the profile directory names the endpoint, the token, the process id and the app version.
  It is created private (Windows: the same user-only descriptor; Unix: mode 0600), written atomically, and removed on a clean shutdown if it still names this server.
  Its `Debug` form never prints the token.
- A client checks, before sending the token, that the pipe is owned by its own user and, when it read the discovery file, that the serving process is the one the file names (`GetNamedPipeServerProcessId`; the peer credentials on Unix).
  An explicit `--endpoint` must be a local pipe path on Windows.
- Permissive by design: every method, mutations included, is available to the local user who holds the token.

## Discovery

```json
{
  "protocol": 1,
  "endpoint": "\\\\.\\pipe\\levelsmith-control-4242-8f3c…",
  "token": "64 hexadecimal characters",
  "pid": 4242,
  "app_version": "0.1.0"
}
```

The profile directory is the one `--profile` gives, else `LEVELSMITH_PROFILE_DIR`, else the app's default profile (`%APPDATA%\levelsmith` on Windows).
`discovery::resolve_profile` is the only place that resolves it: the app's `desktop/src/profile.rs` calls it (through `named_profile_with` and `default_profile_with`), so the app and `appctl` cannot disagree.
A server refuses to start (`StartError::InUse`) when the profile's discovery file names an endpoint that still answers, and replaces a stale file.

## Protocol

Newline-delimited JSON, UTF-8, one message per line (`\r\n` accepted).

```text
-> {"id": 1, "method": "auth", "params": {"token": "…", "protocol": 1}}
<- {"id": 1, "result": {"protocol": 1, "app_version": "0.1.0", "pid": 4242}}
-> {"id": 2, "method": "ui.click", "params": {"target": {"id": "sidebar.search"}}}
<- {"id": 2, "result": {"x": 120.0, "y": 48.0, "id": "sidebar.search"}}
-> {"id": 3, "method": "ui.get", "params": {"id": "missing"}}
<- {"id": 3, "error": {"code": "not_found", "message": "no element `missing` in the frame"}}
-> {"id": 4, "method": "events.subscribe", "params": {"topics": ["notice"]}}
<- {"id": 4, "result": {"subscription": 1}}
<- {"subscription": 1, "event": {"topic": "notice", "level": "info", "text": "Saved"}}
<- {"subscription": 1, "end": {"reason": "the app ended the subscription"}}
```

- A request is `{id, method, params}`; `id` is a number or a string and comes back in the response; `params` may be omitted or `null`.
  The `method` and `params` names follow the Electron automation socket (`electron/automation/socket.ts`).
- A response is `{id, result}` or `{id, error: {code, message, data?}}`.
  `id` is `null` when the request's id could not be read.
- Parameters refuse unknown fields, so a misspelt option fails with `invalid_params` instead of being ignored.
- Requests of one connection are answered one at a time, in the order they were sent; open another connection to run requests side by side.
  A connection whose client closes its side still gets the answers to what it already sent.
- A subscription's events (`{subscription, event}`) arrive between responses, after the response that created it; its end is `{subscription, end: {reason}}`.
  It ends when the app ends it, on `events.unsubscribe`, or when the connection closes; the app's sender then sees the stream closed.
- Limits: a request line is at most 2 MiB (larger: `request_too_large` and the connection closes); a client reads lines of up to 64 MiB (a full-window screenshot); 64 connections at once (more: `busy`); authentication within 10 seconds.

### Error codes

| Code | Meaning |
| --- | --- |
| `unauthorized` | No `auth` first, or a wrong or missing token. |
| `invalid_request` | The line is not a request. |
| `request_too_large` | The line is longer than 2 MiB. |
| `unknown_method` | No method has this name. |
| `invalid_params` | The parameters are missing, unknown or malformed. |
| `not_found` | No window, element, command, subscription or state path has this name. |
| `not_visible` | The element is clipped or outside the window. |
| `disabled` | The command or element cannot act in the current state. |
| `timeout` | A wait ended before its condition held; `data` holds the condition and the last observation. |
| `unavailable` | The app cannot answer now (no window yet, closing); `ui.wait` keeps waiting through it. |
| `unsupported` | This build or platform does not offer it; also a protocol mismatch in `auth`. |
| `busy` | Too many connections are open. |
| `internal` | A failure inside the app. |

## Methods

"Server" methods are answered by the control server from the app's snapshots, so their semantics are defined and tested here; "App" methods are the `Handler`'s.
A `window` parameter may be given to every method that acts on a window; without it, the main window is meant.

| Method | Served | Parameters | Result |
| --- | --- | --- | --- |
| `auth` | Server | `token`, `protocol` | `protocol`, `app_version`, `pid` |
| `app.info` | App | | `name`, `version`, `pid`, `platform`, `protocol`, `profile` |
| `app.quit` | App | | `{}` |
| `app.queue` | App | | `posted`: a message posted to the app's thread (a posted key) is not handled yet; `unsupported` from an app without a message queue |
| `profile.paths` | App | | `root`, `control`, `files` |
| `window.list` | App | | `windows`: `id`, `title`, `bounds`, `scale_factor`, `active`, `maximized`, `fullscreen`, `scheme` |
| `window.focus` | App | `window` | `{}` |
| `window.resize` | App | `window`, `width`, `height` | the window |
| `window.move` | App | `window`, `x`, `y` | the window |
| `window.minimize` | App | `window` | `{}` |
| `window.maximize` | App | `window` | `{}` (toggles) |
| `window.close` | App | `window` | `{}` |
| `window.scheme` | App | `window`, `scheme` (`dark`, `light`; omitted reads) | `scheme` |
| `ui.tree` | Server | a query (below) | `nodes`, `conflicts`; filtered trees keep the matches' ancestors |
| `ui.find` | Server | a query | `nodes`, in tree order |
| `ui.get` | Server | `window`, `id` | one node |
| `ui.click` | App | `window`, `target`, `button`, `modifiers`, `count` (1 to 3) | `x`, `y`, `id` under the pointer |
| `ui.hover` | App | `window`, `target`, `modifiers` | same |
| `ui.press` | App | `window`, `target`, `button`, `modifiers` | same |
| `ui.release` | App | `window`, `target` (optional), `button`, `modifiers` | same |
| `ui.drag` | App | `window`, `from`, `to`, `button`, `modifiers`, `steps` (1 to 1000, default 10) | `from`, `to` |
| `ui.scroll` | App | `window`, `target`, `dx`, `dy`, `unit` (`pixels`, `lines`), `modifiers` | same as click |
| `ui.drop` | App | `window`, `target`, `paths` (absolute, at least one unless leaving), `phase` (`drop`, the default, `hover` or `leave`) | same as click; an app that takes no dropped files answers `unsupported` |
| `ui.focus` | App | `window`, `id` | `{}` |
| `ui.key` | App | `window`, `keys` (keystrokes, checked first) | `{}` |
| `ui.type` | App | `window`, `text`, `id` (focus first) | `{}` |
| `ui.wait` | Server | `window`, `until`, `timeout_ms` (default 5000, at most 10 minutes), `interval_ms` (default 50) | `elapsed_ms`, `node`, `value`, `count` |
| `ui.screenshot` | App | `window`, `id` (crop) | `width`, `height`, `scale_factor`, `data` (base64 PNG) |
| `command.list` | App | `window`, `enabled_only` | `commands`: `id`, `title`, `keys`, `hint`, `scope`, `params`, `surfaces`, `enabled`, `reason` |
| `command.run` | App | `window`, `id`, `args` (names to strings or numbers) | `{}` |
| `state.get` | Server | `path` (dotted `panes.0.chat` or pointer `/panes/0/chat`) | the JSON value |
| `events.subscribe` | Server | `topics` (`tree`, `notice`, `agent`, `command`, `log`; none means all) | `subscription` |
| `events.unsubscribe` | Server | `subscription` | `{}` |
| `log.tail` | App | `lines` (default 100), `level` (minimum) | `lines`: `time`, `level`, `target`, `message` |
| `perf.sample` | App | `window`, `reset` | `uptime_ms`, `period_ms`, `frames`, `memory`, `lists` |

`methods::ALL` is the same table in code; a test checks it covers doc-007, and another that `appctl` has a subcommand for each method.

### Addressing

- An element is addressed by its automation id (`{"id": "sidebar.search"}`), and a pointer aims at the centre of its bounds; a window point is `{"point": {"x": 120, "y": 48}}` in logical pixels.
  `query::locate` resolves a target against a frame and refuses a clipped element with `not_visible`.
- Nodes have the shape of `ui::automation`: `id`, `role`, `label`, `value`, `description`, `states` (only the set flags: `hovered`, `pressed`, `focused`, `focus_visible`, `selected`, `beside` (shown beside the selected item, such as the chat of the split view's other pane), `checked`, `expanded`, `disabled`, `busy`, `unread`, `clipped`), `command`, `bounds`, `parent`, `depth`.
  [`wire`](src/wire.rs) defines them again without GPUI; `ui::automation::Tree` must serialise to exactly that shape.
- A query has `root`, `id`, `id_prefix`, `role` (any of), `states` (flag to required value), `text` (case-sensitive, in the label, value or description), `max_depth`, `limit`.
- Keystrokes use GPUI's syntax: `ctrl-k`, `shift-tab`, `escape`, `ctrl--`, `cmd-alt-up`, `secondary-enter`, `alt-e->é`.
- Ids are unique within a window, and a request reaches one window: the main window, or the one its `window` parameter names.
  A chat's own window (F-072) reuses the ids of the main window's first pane (`pane.1.header`, `pane.1.tabs.chat`, `pane.1.composer.input`, `titlebar.close`) under its root `popout`, so `{"window": 4294967298, "id": "pane.1.composer.input"}` and `{"id": "pane.1.composer.input"}` are two message boxes.
  A window's number comes from `window.list`, or from `state.get` `windows`, whose entries say what each window shows (`kind` `main` or `chat`, `item` the chat's id); it is not stable from one launch to the next.
  `command.list` and `command.run` in a chat's window answer with that window's rules: what acts on its chat, its tabs and its tools runs there, and the main window's commands are refused with `disabled` ("This window shows one chat: use the main window.").
- A `ui.wait` condition (`until`) is one of `{"kind": "exists", "id"}`, `absent`, `state` (`id`, `flag`, `value`), `text` (`id`, `contains`: label or description), `value` (`id`, `contains`), `matches` (`query`, `count`), `app_state` (`path`, `equals`).

### What the desktop app guarantees

The desktop app's handler (`desktop/src/remote/`) gives the methods these meanings:

- Input goes through the window's own dispatch, so hit testing, hover, focus, bindings and handlers run as for a person's input; nothing moves the system cursor or reaches another application.
  A pointer action moves the pointer first; `ui.press` holds its button until `ui.release`, and moves in between carry it.
  A positive `dy` of `ui.scroll` reveals what is below.
  `ui.drop` reports files dragged from the file manager as the platform does (they enter the window over the target, move there, and drop unless `phase` is `hover`; `leave` takes them out of the window): no drag starts on the desktop and no file moves (F-081).
- An input (`ui.click` to `ui.type`), `command.run`, `window.focus`, `window.resize`, `window.maximize` and `window.scheme` answer once the window has painted a frame that shows their effect (at most 500 ms later: a minimized window paints nothing), so a query right after one reads its result.
  What an input starts without finishing, such as a chat the agent server still has to create or load, needs `ui.wait`.
- `ui.key` presses each keystroke as the platform delivers it: a printable key types its character when no binding takes it; a control key (Enter, Tab, Escape) reaches the bindings only, so an Enter nothing handles types nothing.
  Each keystroke is a turn of the application of its own, as a person's are, so what one key starts (a field's change event) is handled before the next key arrives; every keystroke is checked before the first is pressed.
- `ui.type` inserts its text in one piece through the focused element's input handler, as an input method or a paste does: accents, emoji, long text and line breaks become text, and no key is pressed (`\r\n` arrives as `\n`).
  `ui.key enter` is how a script submits.
  Nothing focused that takes text is `disabled`.
- `ui.focus` gives the keyboard to an element inside the app; an element that takes no keyboard is `disabled`.
- No method activates a window through the platform (on Windows, the framework's activation simulates an Alt keypress).
  `window.focus` gives the keyboard to the window inside the app and raises it without activating it; `window.resize`, `window.move` and `window.minimize` never activate; `window.maximize` emulates the system's maximize without activation (Windows has no such command), and toggles back to the previous size.
- `ui.screenshot` asks the compositor for the window's own content (`PrintWindow` with `PW_RENDERFULLCONTENT`), so a window covered by others captures as itself; a minimized one cannot be captured.
  Where the app leaves its window translucent (the sidebar over the blurred backdrop), the capture shows the app's own tint over a near-black ground rather than the blurred desktop a person sees (about `#0E0E10` in the dark scheme); opaque areas are exact.
- `events.subscribe`: `tree` follows each window's frames, at most once every 100 ms; `notice` reports each error the window starts showing, with the id of the element showing it; `agent` reports what the session followers see (`turn.started`, `turn.ended`, `permission.asked`, `permission.replied`, `question.asked`, `question.answered`, `question.dismissed`, `transcript.changed`, `session.resynced`, `session.deleted`); `command` reports every command run, from a click, a chord or `command.run`, and why a refused one was refused; `log` the app's log records.
- `command.list` reports a command that needs an argument as disabled with the reason `needs the argument ...`: whether it can run depends on the argument.
- `perf.sample` measures real frames: from the start of the window's render to the end of its paint, on the app's thread, without the GPU's presentation.

### The app state

`state.get` returns one object (documented in `desktop/src/shell/state.rs`); panes are numbered from 1 as in ids and command arguments:

- `connection`: `agent_server` (a server is configured), `chats` (`loading`, `loaded`, `failed`), `error`.
- `sessions`: `id`, `title`, `project`, `directory`, `updated_ms`, `status` (`idle`, `working`, `needs_approval`, `needs_answer`).
- `sidebar`: `selected`, `width`, `collapsed`, `shown` (the width drawn now: it glides between `width` and 0), `unfolded`, `rows`, `list` (`positions` the list holds, `built` by its last draw, `height`; the list builds only the rows in view, see "Rows out of view" in `native/e2e/README.md`).
- `panes`: `pane`, `focused`, `tab` (`chat`, `terminal`, `changes`), `draft`, and `chat` (null, or `session`, `title`, `directory`, `connection` (`connecting`, `live`, `failed`), `connection_error`, `running`, `messages`, `model`, `effort`, `menu` (`model`, `effort`), `following`, `error`).
- `split` (`split`, `ratio`), `drafts` (session to text), `search` (null, or `query`, `results`, `selected`), `menus` (`pane`, `menu`), `requests` (`pane`, `session`, `kind` (`permission`, `question`), `id`, `title`), `inbox` (`session`, `waits_for`), `notices` (`id`, `level`, `text`).
- `gallery` (null, or `section` while the component gallery covers the window, `gallery.open`).
- `windows` (the entries of `window.list`, each with its `kind` (`main`, `chat`) and `item` (a chat window's chat id) from the window opener), `popouts` (each chat's own window: `window`, `session`, `title`, `tab`, `forwarded` (how often a request for the chat brought it forward instead of opening another), `chat` as `panes` report it, `draft`) and `settings` (`scheme`, the chosen `appearance` (`system`, `light` or `dark`), `system_scheme`, `toolkit_scheme`, `scheme_fading`).

## appctl

```text
appctl [--profile DIR | --endpoint ENDPOINT --token TOKEN] [--json] [--window ID] [--request-timeout MS] <command>
```

Each subcommand is named after its method (`ui.click`) and has a short alias (`click`); `appctl --help` lists them, and `appctl <command> --help` their options.
Results read as text by default and as the app's JSON with `--json`; errors go to standard error (`{"error": {...}, "exit": n}` with `--json`).
`call <method> [json]` sends any method, for methods newer than the command line.

| Command | Example |
| --- | --- |
| `launch` | `appctl launch --profile C:\temp\p1 --agent-url http://127.0.0.1:53817 --agent-token s3cret --background` |
| `info`, `quit`, `paths` | `appctl --profile C:\temp\p1 info` |
| `windows`, `window.focus`, `window.resize W H`, `window.move X Y`, `window.minimize`, `window.maximize`, `window.close`, `scheme [dark\|light]` | `appctl window.resize 1320 860` |
| `tree`, `find`, `get ID` | `appctl find --role row --state selected` |
| `click`, `hover`, `press`, `release`, `drag FROM TO`, `scroll` | `appctl click sidebar.row.ses_1 --count 2`, `appctl drag pane.splitter @600,300` |
| `focus ID`, `key KEYS...`, `type TEXT` | `appctl type --stdin --into pane.1.composer.input < message.txt` |
| `wait` | `appctl wait notice.saved --text Saved --timeout 10000` |
| `screenshot --out FILE [--id ID]` | `appctl screenshot --out captures/pane.png --id pane.1` |
| `commands`, `run ID --arg name=value` | `appctl run chat.open --arg session=ses_1 --arg pane=2` |
| `state [PATH]` | `appctl state connection.status` |
| `events [--topic T] [--count N] [--for MS]` | `appctl --json events --topic notice --count 1` |
| `logs [-n N] [--level L]`, `perf [--reset]` | `appctl logs -n 20 --level warn` |

`wait` takes an element id with `--exists` (the default), `--absent`, `--state FLAG[=false]`, `--text T` or `--value T`; or `--matches '<query JSON>' [--count N]`; or `--path P --equals V` (JSON, or text taken as a string).
`type --stdin` drops one trailing line break, as a shell's `$(...)` does, so a piped message does not press Enter.

`launch` needs an explicit profile (`--profile` or `LEVELSMITH_PROFILE_DIR`): it is for isolated instances, never the owner's default profile.
It starts the desktop executable (`--exe`, by default the `desktop` binary beside `appctl`) with `LEVELSMITH_PROFILE_DIR`, `LEVELSMITH_AGENT_URL`, `LEVELSMITH_AGENT_TOKEN` and, with `--background`, `LEVELSMITH_BACKGROUND=1`, detached from the terminal and without inheriting its handles.
It waits until the instance's `control.json` names the new process and accepts an authenticated connection, then prints the process, the endpoint and the token.
It refuses a profile whose instance still answers, reports an app that exits early (exit 1), and stops one that does not answer within `--timeout` (exit 4).

### Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success. |
| 1 | The app refused or failed the request: `not_found`, `not_visible`, `disabled`, `unavailable`, `unsupported`, `busy`, `internal`; or `launch` failed. |
| 2 | Usage error: bad arguments, or parameters the app rejected (`invalid_params`, `invalid_request`, `unknown_method`, `request_too_large`). |
| 3 | No instance (no `control.json`, nothing listening), connection lost, the endpoint's identity check failed, or `unauthorized`. |
| 4 | Timeout: a `wait` whose condition did not hold, no answer within `--request-timeout`, or a `launch` that did not answer in time. |

### Example session

```powershell
$profile = Join-Path $env:TEMP "hideout-e2e-1"
appctl launch --profile $profile --agent-url $fakeUrl --agent-token $fakePassword --background
$env:LEVELSMITH_PROFILE_DIR = $profile
appctl wait sidebar --timeout 15000
appctl find --prefix sidebar.row. --limit 3
appctl click sidebar.row.ses_1
appctl wait pane.1.composer.input --state focused
"Fix the build, then run the tests." | appctl type --stdin
appctl key enter
appctl wait --matches '{"role": ["message"]}' --count 2 --timeout 30000
appctl screenshot --out captures/sending.png
appctl quit
```

## Embedding the server

```rust
let handler: Arc<dyn control::Handler> = Arc::new(MyHandler::new(/* a channel to the window thread */));
let server = control::Server::start(handler, control::ServerOptions::new(profile_root, version)).await?;
// ...
server.shutdown().await; // or drop it: the discovery file goes either way
```

`Server::start` must run inside a Tokio runtime.
The handler is called from the server's tasks; it forwards each call to the thread that owns the windows and answers when the work is done there.
`examples/stub_app.rs` is a complete, minimal app the tests launch.

## Tests

- `src/` unit tests: protocol round trips and malformed requests, the wire shape the `ui` crate writes, queries, wait conditions, state paths, targets, keystrokes, the discovery file and the token, and (Windows) the pipe's and the discovery file's DACL read back from the system, first-instance squatting, and the server process check.
- `src/bin/appctl/tests.rs`: every subcommand's argument parsing and request, usage errors, and the exit-code mapping.
- `tests/server.rs`: every method through the client; authentication refused without, with a wrong, and with a mismatched-protocol token; malformed and unknown requests; the size limit; 16 concurrent clients; a 12 MiB response; subscriptions that stream then end, are filtered, unsubscribed, or end with their client; in-order answers; `ui.wait` on the tree and on the app state; the discovery file's life; profile ownership; shutdown.
- `tests/cli.rs`: the `appctl` binary against an in-process server (text and JSON output, each exit code, `type --stdin` with accents and line breaks, screenshots, events), and `launch` against `stub_app`.

The Unix transport compiles only on macOS and Linux and has not been built or run from Windows.
