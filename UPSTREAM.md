# Code duplicated from Hideout

Levelsmith is a standalone desktop application with exactly the shell, design system, polish and technology of Hideout's native desktop application.
Kevin decided on 17 December 2026 to duplicate what is needed rather than share crates, and to keep the two products separate for now.
A later merge, where Levelsmith becomes a module of Hideout, stays possible; this file is what makes it cheap.

## Source

| Field | Value |
| --- | --- |
| Repository | `~/Documents/GitHub/hideout` (`https://github.com/kevinbarfleur/hideout`) |
| Branch | `codex/windows-desktop` |
| Commit | `f6b731f3081064cdec8ef4446c9ec2469986a32f` (17 December 2026), the committed tree only, never the working tree of another agent |
| Layout | Same as Hideout: `native/` holds the Cargo workspace and `branding/app.json` sits at the root, so paths inside duplicated crates stay valid unchanged. |

## Duplicated paths

| Path here | Path in Hideout | State |
| --- | --- | --- |
| `native/crates/ui/` | `native/crates/ui/` | Identical to the commit above. |
| `native/crates/control/` | `native/crates/control/` | Identical except the renames of `scripts/sync_upstream.py`: `HIDEOUT_*` variables become `LEVELSMITH_*`, the default profile directory is `levelsmith`, the pipe prefix is `levelsmith-control-`. `python -X utf8 -B scripts/sync_upstream.py --check` proves it. |
| `native/rust-toolchain.toml` | same | Identical. |
| `native/Cargo.lock` | same | Starting point, so every dependency resolves to the version Hideout uses. Cargo prunes what Levelsmith does not use. |
| `native/Cargo.toml` | same | Workspace, toolkit version and build profiles kept; members are Levelsmith's own. Added: `[profile.dev] debug = "line-tables-only"` and no debug information for dependencies, to keep debug builds small on a shared machine. |

## The desktop crate

`native/crates/desktop/` is Hideout's desktop shell (slice 2a), ported from `native/crates/desktop/` at the commit above.
It keeps the window, the title bar and its buttons, the translucent sidebar with its glide, edge and float, the section strip and frame, the settings dialog, the component gallery, the command table, the store and the control surface.
Hideout's chats, agent server, terminal, changes, Git, palette, split, pop-out windows, crash recovery and first run are not ported.
Identifiers `HIDEOUT_*` became `LEVELSMITH_*`; comments that describe a Hideout behaviour the shell lacks say so where the behaviour was.
"Identical" means byte-identical after normalising line endings to LF (the archive wrote CRLF).

| Path here (`native/crates/desktop/`) | Hideout source at `f6b731f` | State |
| --- | --- | --- |
| `Cargo.toml` | same | Adapted: no `agent`, `diff`, `git`, `terminal` or `url` dependencies, no `e2e` or `fake-opencode` test dependencies, no `crash-trigger` feature; fewer `windows-sys` features (no shell calls). Slice 4 adds Levelsmith's `service` crate, and `fake-service` for the tests. |
| `src/main.rs` | same | Adapted: modules of the shell and the library; one background Tokio runtime for the control server and the service's client, as Hideout's is shared with its agent client; `library::connect` looks for the service at launch; no crash capture, recovery or first run. |
| `src/appearance.rs` | same | Identical. |
| `src/appearance/tests.rs` | same | Adapted: mounts the shell without an agent server; the palette's three appearance entries are not tested (no palette). |
| `src/branding.rs` | same | Adapted: no mark (`MARK_SVG` removed); the header shows the display name alone. |
| `src/commands.rs` | same | Adapted: the shell's 12 commands (sidebar, four sections on Mod+1 to Mod+4, gallery, appearance, settings) and slice 4's 15 (`place.open`, `place.tab`, `board.*` on the arrows in a `Board` scope, `board.show`, `board.run`, `activity.filter`, `activity.open`, Hideout's `list.*` keys in a `List` scope, `service.reconnect`); argument kind `Text` only; facts `gallery`, `sidebar_collapsed`, `sidebar_over`, `section`, `places`, `place`, `feed`, `list`. |
| `src/coverage.rs` | same | Adapted: the tree rules on every view the window reaches (four sections in both schemes, a data scene's and a recipe's board, scene and changes, the activity under each filter, the run picker open, collapsed, settings, narrow window, sidebar over the detail, and every section while the service does not answer), the gallery audit unchanged, one `command.run` test per command of the table. In a menu, only items shown whole are aimed at: the run picker's menu scrolls, and its edge fade takes the pointer. Hideout's chat, draft, request, first-run and recovery views are not ported. |
| `src/logging.rs` | same | Adapted: one comment (crash reports are Hideout's). |
| `src/navigation.rs` | same | Adapted: sections Places, Activity, Review, Library with their glyphs and one sentence each (`Section::about`); a place's tabs (`PlaceTab`), the feed's filters (`ActivityFilter`) and the lists the keys walk (`ListKind`); no attention or Chats rules. |
| `src/navigation/tests.rs` | same | Adapted to the four sections. |
| `src/platform.rs` | `src/platform/mod.rs` | Adapted: isolation only (`is_isolated`, `isolated`, `install`); Hideout's clipboard, paths, addresses and held-key modules are not ported. |
| `src/platform/tests.rs` | same | Adapted: the isolation tests only. |
| `src/profile.rs` | same | Adapted: `LEVELSMITH_PROFILE_DIR`, default `%APPDATA%\levelsmith`; no drafts, recent or crash files. |
| `src/remote.rs` | same | Adapted: one comment (the runtime is the shell's own). |
| `src/remote/bridge.rs` | same | Identical. |
| `src/remote/capture.rs` | same | Identical. |
| `src/remote/events.rs` | same | Identical. |
| `src/remote/input.rs` | same | Adapted: the clipboard refusal no longer names Hideout's private clipboard state; tests drop the comparison with Hideout's end-to-end runner and use a section chord instead of the palette's. |
| `src/remote/native.rs` | same | Identical. |
| `src/remote/perf.rs` | same | Identical. |
| `src/remote/report.rs` | same | Adapted: no crash, first-run, connection, clipboard or pop-out reports; `perf.sample` reads the shell's list sizes. |
| `src/remote/settle.rs` | same | Identical. |
| `src/remote/tests.rs` | same | Adapted: no scripted agent server; clicks, hover, drag, wheel, keys and text, command list, state and subscriptions exercised on the sections, the sidebar edge and the gallery's form; the sample counts the recorded service's rows; no agent events, notices or file drops. |
| `src/remote/windows.rs` | same | Identical. |
| `src/shell.rs` | same | Adapted: one detail (no panes or split); `Shell` holds the column, layout, focus, keyboard watch, dispatch, gallery, alerts, and slice 4's places, board keyboard, activity and list keys; one `execute` for the 27 commands; draws again when the library changes; view tests rewritten for the shell's nodes. |
| `src/shell/focus.rs` | same | Adapted: the keyboard falls back to the window's root (Hideout gives it to the focused pane's message box first); tests on the gear, the collapse and the gallery. |
| `src/shell/gallery.rs` | same | Adapted: no palette to close; the undo pill stands over the gallery's composer only; tests without chats. |
| `src/shell/grip.rs` | same | Identical. |
| `src/shell/layout.rs` | same | Adapted: one detail of `PANE_MIN`; no split or header compaction steps. |
| `src/shell/layout/tests.rs` | same | Adapted: one detail; the dock threshold test notes that the detail's minimum never binds without a split. |
| `src/shell/sections.rs` | same | Adapted: four sections; each list and detail is the section's content (`places`, `activity`, `review`), Library keeps an empty list ("Nothing to list yet.") and a detail saying what it will hold; no attention dot. |
| `src/shell/sections/tests.rs` | same | Adapted to the four sections, Library alone saying what it will hold. |
| `src/shell/settings.rs` | same | Adapted: opened without a window argument; its trigger is always the gear; subtitle says the appearance is the one setting for now. |
| `src/shell/sidebar.rs` | same | Adapted: the floating sidebar opens over the detail; the collapsed bar holds "Show sidebar" and the compact strip (no New chat). |
| `src/shell/sidebar/tests.rs` | same | Adapted: keyboard and edge tests without chats, search or split. |
| `src/shell/sidebar_header.rs` | same | Adapted: hide, display name, the connection dot after the name while the service does not answer (Hideout draws it on its mark, see `src/connection.rs` there), free space, settings gear; no new-chat, search or list controls. |
| `src/shell/sidebar_header/tests.rs` | same | Adapted to that header. |
| `src/shell/state.rs` | same | Adapted: `state.get` reports sidebar, layout, navigation, notices (the connection dot while the service does not answer), gallery, and slice 4's service, places, activity, review and lists. |
| `src/shell/title_bar.rs` | same | Identical. |
| `src/shell/window_buttons.rs` | same | Adapted: `width()` removed (Hideout's pane headers measure their fit with it; nothing here does). |
| `src/state.rs` | same | Adapted: keys `sidebar_width`, `sidebar_collapsed`, `last_selection`, `section`, `window_frames`, `appearance`, with Hideout's names and ranges; no panes, tabs, split or projects. |
| `src/state/frame.rs` | same | Adapted: no chat-window framing. |
| `src/state/tests.rs` | same | Adapted: the shell's keys and layout. |
| `src/store.rs` | same | Identical. |
| `src/store/disk.rs` | same | Identical. |
| `src/store/document.rs` | same | Identical. |
| `src/store/tests.rs` | same | Identical. |
| `src/testing.rs` | same | Adapted: `mount_shell(cx)` over a library holding the recorded service's answers, `mount_unreachable(cx)` over one whose service does not answer; no scripted server. |
| `src/windows.rs` | same | Adapted: kinds `Main` and the tests' `Probe` (no chat window); `LEVELSMITH_TEST_WINDOWS`. |
| `src/windows/tests.rs` | same | Adapted: no agent server. |
| `tests/coverage_sources.rs` | same | Adapted: reads `desktop` and `ui` (no terminal or diff crate); exemptions of the chat, split, palette and history code removed. |
| `tests/styling_sources.rs` | same | Adapted: no exemption (Hideout's is the palette's rise). |

Not ported from Hideout's desktop crate: `attachments`, `chat`, `checkout`, `chooser`, `connection`, `crash`, `drafts`, `first_run`, `journeys`, `mention`, `new_chat`, `notices`, `palette`, `preload`, `projects`, `recent`, `runtime`, `session`, `starting`, `testing/scripted`, the shell's chat, pane, split, list, history, pop-out, recovery and project modules, and `tests/clipboard.rs`, `tests/isolation.rs`, `tests/live.rs`.

Outside the crate, `native/check.ps1` and `native/scripts/steps.ps1` are adapted from Hideout's: every step goes through `native/build.ps1`, and the zig check of Hideout's terminal crate is gone.

## Levelsmith's own code

Slice 4 shows the content of the core's local service, read only.
None of it is duplicated; where it follows a Hideout pattern, the pattern is named.

| Path here | Follows in Hideout | What it is |
| --- | --- | --- |
| `native/crates/service/` | `native/crates/agent/` (typed errors, client shape) | The service's contract types, its asynchronous client (reqwest, rustls), and discovery: `LEVELSMITH_SERVICE_URL`, else the service already on 47830, else a child it starts and owns (`python -X utf8 -B serveur.py --port <free>`, no console window, in a job object). Contract tests replay the recordings. |
| `native/crates/fake-service/` | `native/crates/fake-opencode/` | A local stand-in replaying answers recorded from the real service (`recordings/`, GET only), for the client's and the views' tests; a generated image stands in for each render, which was not recorded. |
| `native/crates/desktop/src/library.rs`, `library/fixture.rs`, `library/tests.rs` | the agent client's session store | The service's content as one entity the views read: connection state, each piece loading, ready or failed, the feed polled every 3 s, images decoded off the interface thread and the last 24 kept. |
| `native/crates/desktop/src/shell/content.rs`, `content/tests.rs` | `src/shell/notice.rs`, `src/connection.rs` | What the sections share: loading, failed and unreachable states with Try again, the connection dot, the service's times in the design system's vocabulary. |
| `native/crates/desktop/src/shell/places.rs` | `src/shell/pane_header.rs` (tabs) | The Places sidebar and a place's header, tabs and facts. |
| `native/crates/desktop/src/shell/board.rs` | `ui`'s image tile and viewer | A place's board: the image contain-fitted on the placeholder ground, a grid of thumbnails (a row per light), the run picker, the arrows. |
| `native/crates/desktop/src/shell/scene.rs` | `ui`'s grouped rows | The Outliner and the named changes. |
| `native/crates/desktop/src/shell/activity.rs`, `review.rs` | the chat list's rows | The feed with its filters, and the verdicts. |
| `native/crates/desktop/src/shell/lists.rs` | `src/shell/list/keys.rs` | One tab stop per list, Up, Down, Home and End. The feed and the verdicts move the keyboard without opening, where Hideout's list opens what it reaches. |

## Rules

- A duplicated crate is not edited for Levelsmith's convenience.
  A change Levelsmith needs goes into a Levelsmith crate built on top, or is proposed to Hideout first and synced back.
- Syncing means re-extracting the duplicated paths from a newer Hideout commit with `git archive`, updating the commit above, and running the checks.
- Levelsmith's own crates follow Hideout's design-system contract: every colour, size and duration comes from `ui` tokens, and every interactive element declares its automation node.
