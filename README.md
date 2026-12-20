# Calque

`calque.gd`: the method and tooling with which agents make the places of a Godot game, in layers like sheets of tracing paper (stages, framing, versions).
This repository holds its desktop application, its reference, and the agent kit that a project installs.

## Using Calque in a project

`python -X utf8 -B scripts/init.py <project> --cli <path of calque.py> --gaps <tracker file>` installs the agent kit: a `calque` skill for Claude Code, Codex and OpenCode, a short block in the project's `AGENTS.md` and `CLAUDE.md`, and the guard's rules.
From then on an agent started in the project finds the skill, begins with `calque.py brief`, and works within each place's stage.
See [`agents/README.md`](agents/README.md).

## The application

The desktop application of Calque shows what agents made and lets the person judge it.
It has the shell, design system and finish of Hideout's native desktop application, duplicated here (`UPSTREAM.md`).

Read `docs/brief.md` first: intention, constraints, acceptance gesture and the order of the slices.

The reference of every surface (the agents' command line, the game's remote, the core's HTTP API, the application's commands, `appctl`, the build tools) is in [`docs/reference/`](docs/reference/README.md), written from the sources by `scripts/reference.py`; start there to use Calque as an agent.

## Install

```powershell
pwsh -NoProfile -File scripts/install.ps1
```

Builds the release and installs it for the current user, without administrator rights: `Calque.exe` and its remote `appctl.exe` in `%LOCALAPPDATA%\Programs\Calque`, with `install.json` (version, commit, date, source).
Calque then opens from the Start menu, the desktop shortcut or Win+R `calque`, and appears in Settings > Apps > Installed apps, which uninstalls it (`uninstall.ps1`).
Run it again after any change to the application: an open Calque is set aside and the new build starts at its next launch.
Installing and uninstalling never touch the profile (`%APPDATA%\calque`).

The icon: hand-drawn tracing sheets laid one after another, the newest turning as it is laid (`branding/ICON.md`, made with the `icon-direction` method).
`branding/icon/make.mjs` draws it and writes `branding/icon.svg` (light theme, dark sheets) and `branding/icon-dark-theme.svg` (dark theme, light sheets), which are rendered into the executable by `native/crates/desktop/build.rs`; the application gives its window and its own shortcuts the one of Windows' taskbar theme, and follows a change (`theme_icon.rs`).
Calque is a window application: it opens no command prompt.
Agents read the installed path from the project's `calque.json` (`calque.py brief` says it) and never open the application themselves: they drive it with `appctl`, in the background, on a scratch profile.

## Build

Requirements are Hideout's: Rust through rustup (the toolchain is pinned in `native/rust-toolchain.toml`), Visual Studio 2022 with the C++ workload, Git.

```powershell
cd native
.\build.ps1 build -p ui --example gallery --features gallery
```

Always go through `build.ps1`: it puts rustup's proxies first on PATH, so the toolchain pinned in `rust-toolchain.toml` is used even when a system-wide Rust sits earlier on PATH (on this machine, Rust 1.92 in `C:\Program Files`, which fails on the framework).
It also limits the jobs and lowers the priority, because other agents compile on the same machine.

The gallery is Hideout's component gallery: every control of the design system, in both schemes.
Do not open it from a tool or an agent: windows started by tools must never come in front of the person working on the machine.

## The core's service

The application shows what the Calque core serves over local HTTP: the vignettes and their runs, a data scene's Outliner and named changes, the activity feed, the verdicts and the places' measured costs.
The service is the game repository's `experiences/calque/atelier/serveur.py`; the application changes that repository only through the service, as the agents do (so far: reverting a named change).

At launch the application finds its service (`native/crates/service/src/discovery.rs`):

1. `CALQUE_SERVICE_URL`, such as `http://127.0.0.1:47830`: used as given, never started.
   The application does not write there as the person: that service does not know its token.
2. Otherwise it starts its own: `python -X utf8 -B <project>\experiences\calque\atelier\serveur.py --port <a free port>`, where `<project>` is `CALQUE_PROJECT` or `%USERPROFILE%\Documents\GitHub\advanced-roguelike-prototype`.
   The child has no console window, its output goes to the application's log, and it is in a job object, so it ends with the application however the application ends.
   The application waits up to 30 seconds for it to answer.
   It gives the child a fresh token, `CALQUE_JOUEUR_TOKEN`, with which its writes are believed as the person's (`joueur`).

Until 18 December 2026 a service already answering on the web Atelier's port, 47830, was used as found; the application now always starts its own, so that it can write as the person.
The two services share the core's files: the feed, the scenes and the renders are the same.

Whom the application writes as (`library::writer`): `CALQUE_ACTEUR` when set, so an agent driving the application with `appctl` writes under its own name; otherwise an application in background mode (`CALQUE_BACKGROUND=1`, which only tools start) is `unnamed agent`; otherwise the person, with the token.
An agent never writes as the person, even through the window.

While the service does not answer, every section says what failed and what to do, with Try again, and the sidebar header shows the connection dot.
`appctl state service` reports the connection: status, origin (`named` or `owned`), address, the owned child's process id, whom the application writes as (`writes`) and the write under way (`writing`).

`native/crates/fake-service` replays answers recorded from the real service, for the tests: `fake-service --port <n>` serves them, so the application can be pointed at it with `CALQUE_SERVICE_URL`.
