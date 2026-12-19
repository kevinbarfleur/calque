//! A study's board: the images of one run, a light and a view at a time,
//! full bleed in the viewport (`docs/screens.md`, "Viewport").
//!
//! # Anatomy
//!
//! The image of the light and view shown fills the viewport (cover), on the
//! neutral placeholder ground while it loads. Over it float, on the
//! popover's fill with the floating shadow:
//!
//! - at the top left, the pickers: the view, the light and the run, each
//!   the design system's select (the run's options say when it ran, the
//!   latest first, its images counted and a failure said);
//! - under them, when the scene has moved on since its latest render and
//!   the board shows that render, the fact in the waiting hue: "Rendered at
//!   rev_2ee5d3d9, scene is 3 changes ahead", read from the service's render
//!   state, with Render now, disabled until write access (slice 9);
//! - at the bottom left, the thumbnails: a row per light in the run's order
//!   and a column per view, the shown one ringed in the accent, so the grid
//!   reads as the keys move.
//!
//! Compare with an older run, the selection marker and the composer are
//! later slices (screens.md, "Order of work").
//!
//! # Keys
//!
//! The image is one tab stop that holds the board's keys, as the web
//! Atelier's: Left and Right go to the previous and next view, Up and Down
//! to the previous and next light, and both wrap around (`board.*`, in the
//! `Board` key context). A click on the image or on a thumbnail gives it
//! the keyboard. The focus ring shows for keyboard focus only.
//!
//! # Choice
//!
//! Each study keeps the run, light and view the person chose while the
//! window lives; a choice the run does not have falls back to the run's
//! first light and its first view, the arrival. With no run chosen, the
//! board shows the latest. A run picked in the Runs tab opens on the board.

use super::Shell;
use super::content::{self, counted};
use super::viewport::floating;
use crate::commands::{BoardFacts, Command, Invocation, Runs as _};
use crate::library::{Content, ImageKey, Load};
use crate::metrics::{BOARD_PICKERS_BESIDE, MODE_SWITCH_ROOM, THUMB};
use crate::navigation::{self, Item, ViewportMode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};
use service::model::{RenderState, RunDetail};
use std::sync::Arc;
use ui::automation::{Node, Role};
use ui::interaction::{TrackInteraction as _, tracker};
use ui::metrics::{ATTACHMENT_TILE_HOVER_OPACITY, ATTACHMENT_TILE_PRESSED_OPACITY};
use ui::tokens::{FOCUS_RING, radius, space, stroke, text};
use ui::{
    ActiveTheme as _, Automation as _, Glyph, IconName, LoadingRegion, Pill, Select, SelectOption,
    Status,
};

/// The automation ids of the board's parts.
pub const STAGE: &str = "viewport.board.stage";
pub const STRIP: &str = "viewport.board.strip";
pub const RUN: &str = "viewport.board.run";
pub const VIEW: &str = "viewport.board.view";
/// The button that opens blind pairs on the study (`super::pair`).
pub const PAIRS: &str = "viewport.board.pairs";
pub const LIGHT: &str = "viewport.board.light";
pub const RENDER_STATE: &str = "viewport.board.render_state";

/// What one study's board shows, as the person left it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Board {
    pub run: Option<String>,
    pub light: Option<String>,
    pub view: Option<String>,
}

/// The light and view a board shows of `detail`: its choice when the run
/// has it, else the run's first.
fn shown(board: Option<&Board>, detail: &RunDetail) -> Option<(String, String)> {
    let pick = |chosen: Option<&String>, known: &[String]| {
        chosen
            .filter(|chosen| known.contains(chosen))
            .or_else(|| known.first())
            .cloned()
    };
    Some((
        pick(board.and_then(|board| board.light.as_ref()), &detail.lights)?,
        pick(board.and_then(|board| board.view.as_ref()), &detail.views)?,
    ))
}

/// The neighbour of `current` in `known`, `step` away, around the ends.
fn around(known: &[String], current: &str, step: isize) -> Option<String> {
    let count = known.len() as isize;
    if count == 0 {
        return None;
    }
    let at = known.iter().position(|known| known == current).unwrap_or(0) as isize;
    Some(known[(at + step).rem_euclid(count) as usize].clone())
}

/// A revision as the board names it: its first twelve characters, such as
/// `rev_2ee5d3d9`.
pub(super) fn short_rev(rev: &str) -> &str {
    rev.get(..12).unwrap_or(rev)
}

/// What the render state says, when the scene has moved on since the
/// render or the render's revision is not in its history; `None` when the
/// render is up to date.
pub(super) fn render_fact(state: &RenderState) -> Option<String> {
    let Some(rendered) = state.render_rev.as_deref() else {
        return Some("The latest render recorded no revision of the scene.".into());
    };
    let at = short_rev(rendered);
    match state.behind {
        Some(0) => None,
        Some(behind) => Some(format!(
            "Rendered at {at}, scene is {} ahead",
            counted(behind as usize, "change", "changes")
        )),
        None => Some(format!(
            "Rendered at {at}, which the scene's history does not hold"
        )),
    }
}

impl Shell {
    /// The run a study's board shows: the one chosen, while the study
    /// still has it, else its latest finished one ([`default_run`]).
    pub(super) fn board_run(&self, name: &str, content: &Content) -> Option<String> {
        let runs = runs_of(name, content);
        self.boards
            .get(name)
            .and_then(|board| board.run.clone())
            .filter(|run| runs.contains(run))
            .or_else(|| default_run(name, content))
    }

    /// The light and the view the board of `name` shows of `run`, once
    /// the run is read.
    pub(super) fn board_shown(
        &self,
        name: &str,
        run: &str,
        content: &Content,
    ) -> Option<(String, String)> {
        let detail = content.run(name, run).and_then(Load::ready)?;
        shown(self.boards.get(name), detail)
    }

    /// What the rules read of the open study's board.
    pub(super) fn board_facts(
        &self,
        item: &Item,
        mode: ViewportMode,
        content: &Content,
    ) -> Option<BoardFacts> {
        let name = item.study()?;
        let detail = self
            .board_run(name, content)
            .and_then(|run| content.run(name, &run))
            .and_then(Load::ready);
        Some(BoardFacts {
            name: name.to_string(),
            shown: mode == ViewportMode::Board,
            runs: runs_of(name, content),
            lights: detail
                .map(|detail| detail.lights.clone())
                .unwrap_or_default(),
            views: detail
                .map(|detail| detail.views.clone())
                .unwrap_or_default(),
        })
    }

    /// Asks the library for the run the board shows and its images.
    pub(super) fn want_board(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(library) = crate::library::global(cx) else {
            return;
        };
        let Some(run) = self.board_run(name, library.read(cx).content()) else {
            return;
        };
        let files: Vec<String> = library
            .read(cx)
            .run(name, &run)
            .and_then(Load::ready)
            .map(|detail| detail.images.clone())
            .unwrap_or_default();
        library.update(cx, |library, cx| {
            library.want_run(name, &run, cx);
            for file in &files {
                library.want_image(&ImageKey::new(name, &run, file), cx);
            }
        });
    }

    /// Runs a board command on the open study.
    pub(super) fn move_board(&mut self, invocation: &Invocation, cx: &mut Context<Self>) {
        let Some(name) = navigation::current(cx).study().map(str::to_string) else {
            return;
        };
        let content = crate::library::content(cx);
        let board = self.boards.entry(name.clone()).or_default().clone();
        if invocation.command == Command::BoardRun {
            if let Some(run) = invocation.text_arg("run") {
                self.boards.entry(name.clone()).or_default().run = Some(run.to_string());
            }
            // A run picked elsewhere, as in the Runs tab, opens on the board.
            navigation::set_viewport(ViewportMode::Board, cx);
            self.want_board(&name, cx);
            return;
        }
        let Some(run) = self.board_run(&name, &content) else {
            return;
        };
        let Some(detail) = content.run(&name, &run).and_then(Load::ready) else {
            return;
        };
        let Some((light, view)) = shown(Some(&board), detail) else {
            return;
        };
        let (light, view) = match invocation.command {
            Command::BoardNextView => (Some(light), around(&detail.views, &view, 1)),
            Command::BoardPreviousView => (Some(light), around(&detail.views, &view, -1)),
            Command::BoardNextLight => (around(&detail.lights, &light, 1), Some(view)),
            Command::BoardPreviousLight => (around(&detail.lights, &light, -1), Some(view)),
            Command::BoardShow => (
                invocation.text_arg("light").map(str::to_string),
                invocation.text_arg("view").map(str::to_string),
            ),
            _ => return,
        };
        let board = self.boards.entry(name).or_default();
        board.run = Some(run);
        board.light = light;
        board.view = view;
    }

    /// The board: the image, full bleed, with its pickers, its fact and its
    /// thumbnails floating over it.
    pub(super) fn board_view(
        &mut self,
        name: &str,
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let place = content.place(name);
        let runs = place.map_or(Load::Loading, |place| place.runs.clone());
        if let Some(waiting) = content::waiting_on(content, &runs) {
            return self.detail_waiting(
                "viewport.board",
                &waiting,
                "Reading the runs",
                content,
                cx,
            );
        }
        let Some(run) = self.board_run(name, content) else {
            return self.viewport_note("viewport.board.empty", "This study has no run yet.", cx);
        };
        let detail = content.run(name, &run).cloned().unwrap_or(Load::Loading);
        if let Some(waiting) = content::waiting_on(content, &detail) {
            return self.detail_waiting(
                "viewport.board",
                &waiting,
                "Reading the run's images",
                content,
                cx,
            );
        }
        let Some(detail) = detail.ready().cloned() else {
            return self.viewport_note("viewport.board.empty", "This run could not be read.", cx);
        };
        let Some((light, view)) = shown(self.boards.get(name), &detail) else {
            let note = if detail.ok == Some(false) {
                "This run failed and left no image."
            } else {
                "This run has no image."
            };
            return self.viewport_note("viewport.board.empty", note, cx);
        };
        let file = detail.image(&light, &view).map(str::to_string);
        let picture = file
            .as_ref()
            .and_then(|file| content.image(&ImageKey::new(name, &run, file)).cloned());
        let caption = format!("{light}, {view}");
        let latest = runs_of(name, content).first() == Some(&run);
        let fact = latest
            .then(|| content.vignette(name))
            .flatten()
            .and_then(|vignette| vignette.render_state.as_ref())
            .and_then(render_fact);
        // Beside the mode switch while the viewport is wide, under it when
        // they would meet.
        let top = if self.viewport_width() >= BOARD_PICKERS_BESIDE {
            space::LG
        } else {
            space::LG + MODE_SWITCH_ROOM
        };
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(self.stage(&caption, file.is_some(), picture, window, cx))
            .child(
                div()
                    .absolute()
                    .top(top)
                    .left(space::LG)
                    .right(space::LG)
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(space::SM)
                    .child(self.pickers(name, &run, &detail, (&light, &view), content, cx))
                    .children(fact.map(|fact| self.render_state_fact(fact, cx))),
            )
            // Blind pairs, at the top right, beside the mode switch.
            .child(
                div().absolute().top(space::LG).right(space::LG).child(
                    floating(cx).p(space::XS).child(
                        Pill::new(PAIRS, "Blind pairs")
                            .icon(IconName::Columns2)
                            .runs(Command::PairStart, cx)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let _ = this.run(Invocation::new(Command::PairStart), window, cx);
                            })),
                    ),
                ),
            )
            .child(
                div()
                    .absolute()
                    .bottom(space::LG)
                    .left(space::LG)
                    .child(self.thumbnails(
                        name,
                        &run,
                        &detail,
                        (&light, &view),
                        content,
                        window,
                        cx,
                    )),
            )
            .into_any_element()
    }

    /// The image shown, full bleed: the board's tab stop.
    fn stage(
        &self,
        caption: &str,
        listed: bool,
        picture: Option<Load<Arc<RenderImage>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = cx.theme().colors;
        let ring = self.board_focus.is_focused(window) && window.last_input_was_keyboard();
        let picture: AnyElement = match picture {
            Some(Load::Ready(image)) => img(image)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            Some(Load::Failed(why)) => {
                let said = format!("This image could not be read: {why}");
                div()
                    .text_color(colors.danger)
                    .child(said.clone())
                    .automation(Node::new("viewport.board.image.failed", Role::Status, said))
                    .into_any_element()
            }
            _ if !listed => {
                let said = "The run lists no image for this light and view.";
                div()
                    .text_color(colors.text_secondary)
                    .child(said)
                    .automation(Node::new(
                        "viewport.board.image.missing",
                        Role::Status,
                        said,
                    ))
                    .into_any_element()
            }
            _ => LoadingRegion::new("viewport.board.image.loading", "Loading the image", true)
                .centered()
                .into_any_element(),
        };
        let focus = self.board_focus.clone();
        div()
            .id(STAGE)
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .bg(colors.placeholder())
            .key_context(crate::commands::BOARD_CONTEXT)
            .track_focus(&self.board_focus)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&focus, cx);
            })
            .child(picture)
            .when(ring, |stage| {
                stage.child(
                    div()
                        .absolute()
                        .inset_0()
                        .border(FOCUS_RING)
                        .border_color(colors.focus_ring),
                )
            })
            .automation(
                Node::new(STAGE, Role::Region, "Board")
                    .value(caption.to_string())
                    .focus(&self.board_focus, window),
            )
    }

    /// The view, light and run pickers.
    fn pickers(
        &self,
        name: &str,
        run: &str,
        detail: &RunDetail,
        (light, view): (&str, &str),
        content: &Content,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let entity = cx.entity();
        let views: Vec<SelectOption> = detail
            .views
            .iter()
            .map(|view| SelectOption::new(view.clone(), view.clone()))
            .collect();
        let lights: Vec<SelectOption> = detail
            .lights
            .iter()
            .map(|light| SelectOption::new(light.clone(), light.clone()))
            .collect();
        let shown_light = light.to_string();
        let shown_view = view.to_string();
        let view_picker = Select::new(VIEW, "View", views)
            .selected(view.to_string())
            .runs(Command::BoardShow, cx)
            .on_change({
                let entity = entity.clone();
                move |view, window, cx| {
                    let show = Invocation::new(Command::BoardShow)
                        .text("light", shown_light.clone())
                        .text("view", view.to_string());
                    entity.update(cx, |this, cx| {
                        let _ = this.run(show, window, cx);
                    });
                }
            });
        let light_picker = Select::new(LIGHT, "Light", lights)
            .selected(light.to_string())
            .runs(Command::BoardShow, cx)
            .on_change({
                let entity = entity.clone();
                move |light, window, cx| {
                    let show = Invocation::new(Command::BoardShow)
                        .text("light", light.to_string())
                        .text("view", shown_view.clone());
                    entity.update(cx, |this, cx| {
                        let _ = this.run(show, window, cx);
                    });
                }
            });
        floating(cx)
            .max_w_full()
            .flex_wrap()
            .gap(space::XS)
            .p(space::XS)
            .child(view_picker)
            .child(light_picker)
            .children(self.run_picker(name, run, content, cx))
    }

    /// The run picker: each run by its time, the latest first.
    fn run_picker(
        &self,
        name: &str,
        shown: &str,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let runs = content.place(name)?.runs.ready()?;
        let mut options = Vec::new();
        for (index, run) in runs.iter().enumerate() {
            let title = format!("Run {} of {}", runs.len() - index, runs.len());
            let mut notes = Vec::new();
            if let Some(moment) = content::run_moment(&run.run, run.t.as_deref(), cx) {
                notes.push(moment.to_string());
            }
            if index == 0 {
                notes.push("Latest".to_string());
            }
            if run.ok == Some(false) {
                notes.push("Failed".to_string());
            }
            notes.extend(unfinished(run, index).map(str::to_string));
            notes.push(counted(run.images.len(), "image", "images"));
            options.push(SelectOption::new(run.run.clone(), title).subtitle(notes.join(", ")));
        }
        let view = cx.entity();
        Some(
            Select::new(RUN, "Run", options)
                .selected(shown.to_string())
                .runs(Command::BoardRun, cx)
                .on_change(move |run, window, cx| {
                    let pick = Invocation::new(Command::BoardRun).text("run", run.to_string());
                    view.update(cx, |this, cx| {
                        let _ = this.run(pick, window, cx);
                    });
                })
                .into_any_element(),
        )
    }

    /// The scene has moved on since the render shown: the fact, and Render
    /// now, disabled with its reason until write access.
    fn render_state_fact(&self, fact: String, cx: &mut Context<Self>) -> AnyElement {
        let colors = cx.theme().colors;
        let reason = self.refusal(Command::RenderStart, cx);
        floating(cx)
            .max_w_full()
            .flex_wrap()
            .gap(space::SM)
            .pl(space::MD)
            .pr(space::XS)
            .py(space::XS)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(space::SM)
                    .text_size(text::SMALL.0)
                    .line_height(text::SMALL.1)
                    .text_color(colors.text)
                    .child(super::status_bar::dot(colors.hue(Status::Waiting).solid))
                    .child(fact.clone())
                    .automation(Node::new(RENDER_STATE, Role::Status, fact)),
            )
            .child(
                Pill::new("viewport.board.render", "Render now")
                    .icon(IconName::Play)
                    .disabled(reason.is_some())
                    .when_some(reason, |pill, reason| {
                        pill.tooltip(format!("Render now\n{reason}"))
                    })
                    .runs(Command::RenderStart, cx),
            )
            .into_any_element()
    }

    /// A thumbnail per image of the run.
    #[expect(
        clippy::too_many_arguments,
        reason = "the board's pieces, read once per frame"
    )]
    fn thumbnails(
        &self,
        name: &str,
        run: &str,
        detail: &RunDetail,
        shown: (&str, &str),
        content: &Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut rows = Vec::new();
        for light in &detail.lights {
            let mut tiles = Vec::new();
            for view in &detail.views {
                let Some(file) = detail.image(light, view) else {
                    continue;
                };
                let picture = content.image(&ImageKey::new(name, run, file)).cloned();
                let selected = shown == (light.as_str(), view.as_str());
                tiles.push(self.tile(light, view, picture, selected, window, cx));
            }
            rows.push(div().flex().flex_none().gap(space::XS).children(tiles));
        }
        floating(cx)
            .id(STRIP)
            .flex_col()
            .items_start()
            .gap(space::XS)
            .p(space::SM)
            .children(rows)
            .automation(Node::new(STRIP, Role::List, "Images of the run"))
    }

    fn tile(
        &self,
        light: &str,
        view: &str,
        picture: Option<Load<Arc<RenderImage>>>,
        selected: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let id: SharedString = format!("{STRIP}.{light}.{view}").into();
        let element = ElementId::Name(id.clone());
        let state = tracker(&element, window, cx);
        let interaction = *state.read(cx);
        let opacity = if interaction.is_pressed() {
            ATTACHMENT_TILE_PRESSED_OPACITY
        } else if interaction.hovered {
            ATTACHMENT_TILE_HOVER_OPACITY
        } else {
            1.
        };
        let inner = radius::CONTROL - stroke::HAIRLINE;
        let body: Option<AnyElement> = match &picture {
            Some(Load::Ready(image)) => Some(
                img(image.clone())
                    .size_full()
                    .rounded(inner)
                    .object_fit(ObjectFit::Cover)
                    .opacity(opacity)
                    .into_any_element(),
            ),
            Some(Load::Failed(_)) => Some(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Glyph::ROW.icon(IconName::ImageOff, colors.text_tertiary))
                    .into_any_element(),
            ),
            _ => None,
        };
        let label = format!("{light}, {view}");
        let show = Invocation::new(Command::BoardShow)
            .text("light", light.to_string())
            .text("view", view.to_string());
        let focus = self.board_focus.clone();
        let node = Node::new(id.clone(), Role::Button, label)
            .selected(selected)
            .busy(picture.as_ref().is_none_or(Load::is_loading))
            .hovered(interaction.hovered)
            .pressed(interaction.is_pressed())
            .command(Command::BoardShow.id());
        div()
            .id(element)
            .relative()
            .flex_none()
            .w(THUMB.0)
            .h(THUMB.1)
            .rounded(radius::CONTROL)
            .border(stroke::HAIRLINE)
            .border_color(colors.hairline())
            .bg(colors.placeholder())
            .cursor_pointer()
            .track_interaction(&state)
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.run(show.clone(), window, cx).is_ok() {
                    window.focus(&focus, cx);
                }
            }))
            .children(body)
            .when(selected, |tile| {
                tile.child(
                    div()
                        .absolute()
                        .top(-FOCUS_RING)
                        .bottom(-FOCUS_RING)
                        .left(-FOCUS_RING)
                        .right(-FOCUS_RING)
                        .rounded(radius::CONTROL + FOCUS_RING)
                        .border(FOCUS_RING)
                        .border_color(colors.primary),
                )
            })
            .automation(node)
            .into_any_element()
    }

    /// The open study's board as `state.get` reports it under `board`.
    pub(super) fn board_state(&self, cx: &App) -> Value {
        let item = navigation::current(cx);
        let Some(name) = item.study() else {
            return Value::Null;
        };
        let content = crate::library::content(cx);
        let run = self.board_run(name, &content);
        let detail = run
            .as_deref()
            .and_then(|run| content.run(name, run))
            .and_then(Load::ready);
        let shown = detail.and_then(|detail| shown(self.boards.get(name), detail));
        let image = run.as_deref().zip(detail).zip(shown.as_ref()).and_then(
            |((run, detail), (light, view))| {
                let file = detail.image(light, view)?;
                let state = content
                    .image(&ImageKey::new(name, run, file))
                    .map_or("missing", Load::key);
                Some(json!({ "file": file, "state": state }))
            },
        );
        let render_state = content
            .vignette(name)
            .and_then(|vignette| vignette.render_state.as_ref())
            .map(|state| {
                json!({
                    "scene_rev": state.scene_rev,
                    "render_rev": state.render_rev,
                    "behind": state.behind,
                    "changes": state.changes,
                    "fact": render_fact(state),
                })
            });
        json!({
            "study": name,
            "run": run,
            "detail": run.as_deref().and_then(|run| content.run(name, run)).map(Load::key),
            "light": shown.as_ref().map(|(light, _)| light),
            "view": shown.as_ref().map(|(_, view)| view),
            "lights": detail.map(|detail| detail.lights.clone()),
            "views": detail.map(|detail| detail.views.clone()),
            "image": image,
            "shown": navigation::viewport(cx) == ViewportMode::Board,
            "render_state": render_state,
        })
    }
}

/// The run a study's board shows unless the person chose one: its latest
/// finished render, so that a render under way (no image, no revision yet)
/// does not empty the board; its latest run when none has finished.
pub(super) fn default_run(name: &str, content: &Content) -> Option<String> {
    match content.place(name).and_then(|place| place.runs.ready()) {
        Some(runs) => runs
            .iter()
            .find(|run| !run.rendering)
            .or_else(|| runs.first())
            .map(|run| run.run.clone()),
        None => runs_of(name, content).into_iter().next(),
    }
}

/// What a run whose render has not ended is: the newest one renders now;
/// an older one was cut short.
pub(super) fn unfinished(run: &service::model::Run, index: usize) -> Option<&'static str> {
    run.rendering.then_some(if index == 0 {
        "Rendering"
    } else {
        "Unfinished"
    })
}

/// A study's runs, newest first: read, or as its vignette lists them.
pub(super) fn runs_of(name: &str, content: &Content) -> Vec<String> {
    match content.place(name).and_then(|place| place.runs.ready()) {
        Some(runs) => runs.iter().map(|run| run.run.clone()).collect(),
        None => content
            .vignette(name)
            .map(|vignette| vignette.runs.clone())
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::{around, render_fact, short_rev};
    use service::model::RenderState;

    /// A render under way lists a run without images nor revision: the
    /// board keeps the latest finished run, and names the new one.
    #[test]
    fn a_render_under_way_does_not_take_the_board() {
        use crate::library::Load;
        use crate::library::fixture::{LATEST, SCENE, recorded_content};
        use std::sync::Arc;
        let mut content = recorded_content();
        assert_eq!(super::default_run(SCENE, &content).as_deref(), Some(LATEST));
        let place = content.places.get_mut(SCENE).unwrap();
        let mut runs = place.runs.ready().unwrap().as_ref().clone();
        let mut under_way = runs[0].clone();
        under_way.run = "20261218-070000-000".into();
        under_way.rendering = true;
        under_way.images.clear();
        under_way.rev = None;
        under_way.ok = None;
        assert_eq!(super::unfinished(&under_way, 0), Some("Rendering"));
        assert_eq!(super::unfinished(&under_way, 3), Some("Unfinished"));
        assert_eq!(super::unfinished(&runs[0], 0), None);
        runs.insert(0, under_way);
        place.runs = Load::Ready(Arc::new(runs));
        assert_eq!(super::default_run(SCENE, &content).as_deref(), Some(LATEST));
    }

    #[test]
    fn the_board_wraps_around_its_ends() {
        let known: Vec<String> = ["a", "b", "c"].map(String::from).to_vec();
        assert_eq!(around(&known, "c", 1).as_deref(), Some("a"));
        assert_eq!(around(&known, "a", -1).as_deref(), Some("c"));
        assert_eq!(around(&known, "b", 1).as_deref(), Some("c"));
        assert_eq!(around(&[], "a", 1), None);
    }

    #[test]
    fn the_render_state_says_how_far_the_scene_has_moved_on() {
        let state = |render: Option<&str>, behind: Option<u32>| RenderState {
            scene_rev: "rev_7873a68a9ba5".into(),
            render_rev: render.map(String::from),
            behind,
            changes: Vec::new(),
        };
        assert_eq!(short_rev("rev_2ee5d3d981aa"), "rev_2ee5d3d9");
        assert_eq!(short_rev("rev_1"), "rev_1");
        assert_eq!(
            render_fact(&state(Some("rev_2ee5d3d981aa"), Some(3))).as_deref(),
            Some("Rendered at rev_2ee5d3d9, scene is 3 changes ahead")
        );
        assert_eq!(
            render_fact(&state(Some("rev_2ee5d3d981aa"), Some(1))).as_deref(),
            Some("Rendered at rev_2ee5d3d9, scene is 1 change ahead")
        );
        assert_eq!(render_fact(&state(Some("rev_7873a68a9ba5"), Some(0))), None);
        assert!(render_fact(&state(Some("rev_0"), None)).is_some());
        assert!(render_fact(&state(None, None)).is_some());
    }
}
