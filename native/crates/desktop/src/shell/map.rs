//! The Map: the open study's plan seen from above, as the core draws it
//! (`GET /api/scenes/<name>/plan`, the core's `plan.py`): the ground in
//! the scene's palette shaded by its relief, each entity's footprint, the
//! views' cones with their names, and the lamps, north up, with a scale bar.
//!
//! A click on an entity selects it in the Outliner (`outliner.select`), a
//! click on bare ground clears the selection (`outliner.clear`); the
//! selected entity is outlined and named.
//!
//! A zone of the dedale has its plan too (`GET /api/places/<name>/plan`):
//! its graph's places and links, its routes and the game's stations. It
//! has no Outliner: a click picks a place or a link on the Map itself, and
//! the header names it. While the zone's game runs (Live), the walker is
//! drawn where it stands and looks, read from the game's remote, and
//! `map.go` (Go there) puts it on the picked place. Three layers show or hide
//! (`map.layer`): Entities, Views, the Route a zone's built place measured
//! and a 10 m Grid. The plan is read again
//! when the scene's revision changes; the older one stays drawn meanwhile.
//! Where the plan lies in the window, and each entity's centre there, is
//! reported under `map` by `state.get`, so an agent can point at one.

use super::Shell;
use super::viewport::floating;
use crate::commands::{Command, Invocation, MAP_LAYERS, Runs as _};
use crate::library::{Content, PlanRead};
use crate::metrics::map as m;
use crate::navigation::Item;
use crate::shell::live::{self, Walker};
use gpui_kit::*;
use serde_json::{Map, Value, json};
use service::model::{Plan, PlanShape, ShapeForm};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use ui::automation::{Node, Role};
use ui::tokens::{space, text};
use ui::{ActiveTheme as _, Automation as _, Pill};

/// The automation ids of the Map's parts.
pub const MAP: &str = "viewport.map";
pub const LAYERS: &str = "viewport.map.layers";
pub const HEADER: &str = "viewport.map.header";
pub const GO: &str = "viewport.map.go";
pub const PICKED: &str = "viewport.map.picked";
pub const MEASURES: &str = "viewport.map.measures";

/// How far above a place's height the walker is asked to stand: the game
/// finds the floor from 1 m above to 4 m under the asked feet.
const GO_ABOVE: f32 = 0.5;

/// The grid's spacing, metres.
const GRID: f32 = 10.;
/// How many times a name moves down past the names it would cover.
const LABEL_MOVES: usize = 4;
/// The scale bar's round lengths, metres.
const ROUND_LENGTHS: [f32; 7] = [5., 10., 20., 50., 100., 200., 500.];

/// The Map's layers, and where the plan lay in the window when last painted.
pub(super) struct MapState {
    pub entities: bool,
    pub views: bool,
    pub route: bool,
    pub grid: bool,
    /// The entity picked on a zone's plan, by the zone's key: a zone has
    /// no Outliner to hold it.
    picked: HashMap<String, String>,
    placed: Rc<Cell<Option<Placement>>>,
}

impl Default for MapState {
    fn default() -> Self {
        Self {
            entities: true,
            views: true,
            route: true,
            grid: false,
            picked: HashMap::new(),
            placed: Rc::new(Cell::new(None)),
        }
    }
}

impl MapState {
    fn shows(&self, layer: &str) -> bool {
        match layer {
            "entities" => self.entities,
            "views" => self.views,
            "route" => self.route,
            _ => self.grid,
        }
    }

    /// `map.layer`: shows the layer if hidden, hides it if shown.
    pub fn toggle(&mut self, layer: &str) {
        match layer {
            "entities" => self.entities = !self.entities,
            "views" => self.views = !self.views,
            "route" => self.route = !self.route,
            "grid" => self.grid = !self.grid,
            _ => {}
        }
    }
}

fn layer_label(layer: &str) -> &'static str {
    match layer {
        "entities" => "Entities",
        "views" => "Views",
        "route" => "Route",
        _ => "Grid",
    }
}

/// The plan fitted in the canvas: the window position of its north-west
/// corner and its pixels a metre.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placement {
    left: f32,
    top: f32,
    scale: f32,
    x0: f32,
    z0: f32,
}

impl Placement {
    fn fit(bounds: Bounds<Pixels>, extent: [f32; 4]) -> Option<Self> {
        let [x0, x1, z0, z1] = extent;
        let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
        let margin = m::MARGIN.as_f32();
        let (span_x, span_z) = (x1 - x0, z1 - z0);
        if span_x <= 0. || span_z <= 0. || w <= 2. * margin || h <= 2. * margin {
            return None;
        }
        let scale = ((w - 2. * margin) / span_x).min((h - 2. * margin) / span_z);
        Some(Self {
            left: bounds.origin.x.as_f32() + (w - span_x * scale) / 2.,
            top: bounds.origin.y.as_f32() + (h - span_z * scale) / 2.,
            scale,
            x0,
            z0,
        })
    }

    fn at(&self, x: f32, z: f32) -> Point<Pixels> {
        point(
            px(self.left + (x - self.x0) * self.scale),
            px(self.top + (z - self.z0) * self.scale),
        )
    }

    fn metres(&self, at: Point<Pixels>) -> (f32, f32) {
        (
            self.x0 + (at.x.as_f32() - self.left) / self.scale,
            self.z0 + (at.y.as_f32() - self.top) / self.scale,
        )
    }
}

/// A colour of the scene's own, `#rrggbb`, muted toward the dark grey by
/// `mute` (none for an entity, `m::MUTE` for the ground). These colours are
/// the scene's data, not the editor's style; one that does not read is a
/// middle grey.
fn scene_color(color: &str, mute: f32) -> Hsla {
    let value = color
        .strip_prefix('#')
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .unwrap_or(0x808080);
    let channel = |shift: u32| {
        let c = ((value >> shift) & 0xff) as f32 / 255.;
        c * (1. - mute) + m::MUTE_GREY * mute
    };
    Rgba {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: 1.,
    }
    .into()
}

/// Where an entity's name and its click point lie: a disc's centre, a
/// polygon's centroid, a line's or a hedge's middle point.
fn centre(shape: &PlanShape) -> Option<(f32, f32)> {
    match shape.form {
        ShapeForm::Circle => shape.at.map(|[x, z]| (x, z)),
        ShapeForm::Polygon if !shape.points.is_empty() => {
            let n = shape.points.len() as f32;
            let (x, z) = shape
                .points
                .iter()
                .fold((0., 0.), |(x, z), [px, pz]| (x + px, z + pz));
            Some((x / n, z / n))
        }
        ShapeForm::Line | ShapeForm::Dots => shape
            .points
            .get(shape.points.len() / 2)
            .map(|[x, z]| (*x, *z)),
        _ => None,
    }
}

fn segment_distance(p: (f32, f32), a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dz * dz;
    let t = if length > 0. {
        (((p.0 - a[0]) * dx + (p.1 - a[1]) * dz) / length).clamp(0., 1.)
    } else {
        0.
    };
    let (x, z) = (a[0] + t * dx, a[1] + t * dz);
    (p.0 - x).hypot(p.1 - z)
}

fn inside(p: (f32, f32), points: &[[f32; 2]]) -> bool {
    let mut odd = false;
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        if (a[1] > p.1) != (b[1] > p.1) && p.0 < a[0] + (p.1 - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        {
            odd = !odd;
        }
    }
    odd
}

/// Whether the point `p`, metres, lies on the shape; `slack` widens thin
/// shapes so a click lands on them.
fn hits(shape: &PlanShape, p: (f32, f32), slack: f32) -> bool {
    match shape.form {
        ShapeForm::Circle => shape
            .at
            .is_some_and(|[x, z]| (p.0 - x).hypot(p.1 - z) <= shape.r.unwrap_or(1.).max(slack)),
        ShapeForm::Polygon => inside(p, &shape.points),
        ShapeForm::Line => shape.points.windows(2).any(|pair| {
            segment_distance(p, pair[0], pair[1]) <= shape.width.unwrap_or(1.) / 2. + slack / 2.
        }),
        ShapeForm::Dots => shape
            .points
            .iter()
            .any(|[x, z]| (p.0 - x).hypot(p.1 - z) <= shape.r.unwrap_or(1.) + slack / 2.),
        ShapeForm::Other => false,
    }
}

/// The entity under `p`, metres, the topmost first. A mountain's foot
/// spreads past the ground and is never picked from the plan.
fn entity_at(plan: &Plan, p: (f32, f32), slack: f32) -> Option<&PlanShape> {
    plan.shapes
        .iter()
        .rev()
        .filter(|shape| shape.kind != "montagne")
        .find(|shape| hits(shape, p, slack))
}

fn disc(centre: Point<Pixels>, radius: Pixels, fill: Hsla) -> PaintQuad {
    quad(
        Bounds::centered_at(centre, size(radius * 2., radius * 2.)),
        Corners::all(radius),
        fill,
        Edges::all(px(0.)),
        transparent_black(),
        BorderStyle::Solid,
    )
}

fn ring(centre: Point<Pixels>, radius: Pixels, width: Pixels, color: Hsla) -> PaintQuad {
    quad(
        Bounds::centered_at(centre, size(radius * 2., radius * 2.)),
        Corners::all(radius),
        transparent_black(),
        Edges::all(width),
        color,
        BorderStyle::Solid,
    )
}

fn polyline(points: &[Point<Pixels>], width: Pixels, closed: bool) -> Option<Path> {
    let (first, rest) = points.split_first()?;
    let mut builder = PathBuilder::stroke(width);
    builder.move_to(*first);
    for point in rest {
        builder.line_to(*point);
    }
    if closed {
        builder.close();
    }
    builder.build().ok()
}

fn polygon(points: &[Point<Pixels>]) -> Option<Path> {
    let (first, rest) = points.split_first()?;
    let mut builder = PathBuilder::fill();
    builder.move_to(*first);
    for point in rest {
        builder.line_to(*point);
    }
    builder.close();
    builder.build().ok()
}

/// How far down `plate` moves so it covers none of `taken`: past the lowest
/// plate it meets, `gap` below it, again while it meets another, a few
/// times at most.
fn make_room(plate: Bounds<Pixels>, taken: &[Bounds<Pixels>], gap: Pixels) -> Pixels {
    let mut step = px(0.);
    for _ in 0..LABEL_MOVES {
        let moved = Bounds::new(point(plate.origin.x, plate.origin.y + step), plate.size);
        let Some(below) = taken
            .iter()
            .filter(|other| other.intersects(&moved))
            .map(|other| other.bottom())
            .reduce(Pixels::max)
        else {
            break;
        };
        step += below - moved.top() + gap;
    }
    step
}

/// A name on a dark plate, its left edge at `at`. A plate that would
/// cover one in `taken` moves down past it, a few times at most; the plate
/// written is added to `taken`.
fn label(
    text_: &str,
    at: Point<Pixels>,
    color: Hsla,
    plate_color: Hsla,
    taken: &mut Vec<Bounds<Pixels>>,
    window: &mut Window,
    cx: &mut App,
) {
    let text_ = SharedString::from(text_.to_string());
    let run = TextRun {
        len: text_.len(),
        font: Font {
            weight: FontWeight::MEDIUM,
            ..font(ui::fonts::SANS)
        },
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(text_, m::LABEL, &[run], None);
    let plate = Bounds::new(
        point(at.x - m::LABEL_PAD, at.y - m::LABEL_HEIGHT / 2.),
        size(line.width + m::LABEL_PAD * 2., m::LABEL_HEIGHT),
    );
    let step = make_room(plate, taken, m::LABEL_GAP);
    let (at, plate) = (
        point(at.x, at.y + step),
        Bounds::new(point(plate.origin.x, plate.origin.y + step), plate.size),
    );
    taken.push(plate);
    window.paint_quad(quad(
        plate,
        Corners::all(m::LABEL_RADIUS),
        plate_color,
        Edges::all(px(0.)),
        transparent_black(),
        BorderStyle::Solid,
    ));
    let _ = line.paint(
        point(at.x, at.y - m::LABEL / 2.),
        m::LABEL,
        TextAlign::Left,
        None,
        window,
        cx,
    );
}

/// What one frame of the Map paints.
struct Painting {
    plan: Arc<Plan>,
    entities: bool,
    views: bool,
    route: bool,
    grid: bool,
    selected: Option<String>,
    /// The selected entity's ring and name plate: the theme's link blue,
    /// which reads over the fields and the dark plates in either theme.
    selection: Hsla,
    /// The running game's walker, on a zone's plan.
    walker: Option<Walker>,
    placed: Rc<Cell<Option<Placement>>>,
}

fn paint(bounds: Bounds<Pixels>, painting: &Painting, window: &mut Window, cx: &mut App) {
    let plan = &painting.plan;
    let Some(placed) = Placement::fit(bounds, plan.extent) else {
        painting.placed.set(None);
        return;
    };
    painting.placed.set(Some(placed));
    let [x0, x1, z0, z1] = plan.extent;
    // The plan stops at its extent: a mountain's foot or a long cone is cut
    // there, never drawn over the viewport's overlays. The names stay in
    // the viewport.
    let ground = Bounds::from_corners(placed.at(x0, z0), placed.at(x1, z1));
    window.with_content_mask(Some(ContentMask { bounds: ground }), |window| {
        paint_plan(painting, &placed, window);
    });
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        paint_names(painting, &placed, window, cx);
        paint_scale(bounds, &placed, window, cx);
    });
}

/// The ground, the grid, the entities, the views' cones, the lamps and the
/// selection's ring.
fn paint_plan(painting: &Painting, placed: &Placement, window: &mut Window) {
    let plan = &painting.plan;
    let scale = placed.scale;
    let ground = &plan.ground;
    // A cell overlaps its neighbours by half a pixel: no seam between them.
    let side = ground.step * scale + m::SEAM.as_f32();
    for (k, cell) in ground.cells.iter().enumerate() {
        let (i, j) = ((k % ground.cols) as f32, (k / ground.cols) as f32);
        let corner = placed.at(ground.x0 + i * ground.step, ground.z0 + j * ground.step);
        window.paint_quad(fill(
            Bounds::new(corner, size(px(side), px(side))),
            scene_color(cell, m::MUTE),
        ));
    }
    let [x0, x1, z0, z1] = plan.extent;
    if painting.grid {
        let line = m::grid();
        let mut x = (x0 / GRID).ceil() * GRID;
        while x <= x1 {
            let top = placed.at(x, z0);
            window.paint_quad(fill(
                Bounds::new(top, size(m::GRID_LINE, px((z1 - z0) * scale))),
                line,
            ));
            x += GRID;
        }
        let mut z = (z0 / GRID).ceil() * GRID;
        while z <= z1 {
            let left = placed.at(x0, z);
            window.paint_quad(fill(
                Bounds::new(left, size(px((x1 - x0) * scale), m::GRID_LINE)),
                line,
            ));
            z += GRID;
        }
    }
    if painting.entities {
        for shape in &plan.shapes {
            paint_shape(shape, placed, window);
        }
    }
    // The route the built place measured, under the views' cones.
    if painting.route
        && let Some(walked) = &plan.walked
    {
        for [x, z] in walked.path.iter().flatten() {
            let at = placed.at(*x, *z);
            window.paint_quad(disc(at, m::STEP, m::step()));
            window.paint_quad(ring(at, m::STEP, m::STEP_EDGE, m::step_edge()));
        }
    }
    if painting.views {
        for view in &plan.views {
            let [ex, ez] = view.eye;
            let heading = (view.target[1] - ez).atan2(view.target[0] - ex);
            let edge = |angle: f32| {
                placed.at(ex + view.reach * angle.cos(), ez + view.reach * angle.sin())
            };
            let cone = [
                placed.at(ex, ez),
                edge(heading - view.half_angle),
                edge(heading + view.half_angle),
            ];
            // A station the built place does not have yet: an empty cone
            // and an empty eye, in amber.
            if !view.built {
                if let Some(path) = polyline(&cone, m::EDGE, true) {
                    window.paint_path(path, m::unbuilt().opacity(m::CONE_EDGE));
                }
                window.paint_quad(disc(cone[0], m::EYE, m::backdrop()));
                window.paint_quad(ring(cone[0], m::EYE, m::EDGE, m::unbuilt()));
                continue;
            }
            if let Some(path) = polygon(&cone) {
                window.paint_path(path, m::cone().opacity(m::CONE_FILL));
            }
            if let Some(path) = polyline(&cone, m::EDGE, true) {
                window.paint_path(path, m::cone().opacity(m::CONE_EDGE));
            }
            window.paint_quad(disc(cone[0], m::EYE, m::eye()));
            window.paint_quad(ring(cone[0], m::EYE, m::EDGE, m::eye_edge()));
        }
    }
    for lamp in &plan.lamps {
        let at = placed.at(lamp.at[0], lamp.at[1]);
        window.paint_quad(disc(at, m::LAMP, scene_color(&lamp.color, 0.)));
        window.paint_quad(ring(at, m::LAMP, m::EDGE, m::eye_edge()));
    }
    if let Some(shape) = selected(painting) {
        paint_selection(shape, placed, painting.selection, window);
    }
    if let Some(walker) = painting.walker {
        paint_walker(walker, placed, window);
    }
}

/// Where the walker's feet lie on the plan, and the way it looks: the
/// camera looks down -z turned by its heading.
fn walker_on_plan(walker: Walker) -> ((f32, f32), (f32, f32)) {
    let heading = walker.heading_deg.to_radians();
    (
        (walker.feet[0], walker.feet[2]),
        (-heading.sin(), -heading.cos()),
    )
}

fn paint_walker(walker: Walker, placed: &Placement, window: &mut Window) {
    let ((x, z), (dx, dz)) = walker_on_plan(walker);
    let at = placed.at(x, z);
    let nose = m::WALKER_NOSE.as_f32();
    let side = m::WALKER.as_f32();
    // A dart: its tip where the walker looks, its base across its feet.
    let dart = [
        point(at.x + px(dx * nose), at.y + px(dz * nose)),
        point(at.x + px(-dz * side), at.y + px(dx * side)),
        point(at.x + px(dz * side), at.y + px(-dx * side)),
    ];
    if let Some(path) = polygon(&dart) {
        window.paint_path(path, m::walker());
    }
    window.paint_quad(disc(at, m::WALKER, m::walker()));
    window.paint_quad(ring(at, m::WALKER, m::WALKER_EDGE, m::eye()));
}

fn selected(painting: &Painting) -> Option<&PlanShape> {
    let id = painting.selected.as_deref()?;
    painting.plan.shapes.iter().find(|shape| shape.entity == id)
}

/// The names: the selected entity's first, on a plate of the selection's
/// colour, then the
/// buildings' and the views'. A name that would cover one already written
/// moves down beside it.
fn paint_names(painting: &Painting, placed: &Placement, window: &mut Window, cx: &mut App) {
    let plan = &painting.plan;
    let mut taken = Vec::new();
    let beside = |(x, z): (f32, f32)| {
        let at = placed.at(x, z);
        point(at.x + m::LABEL_BESIDE, at.y + m::LABEL_BESIDE)
    };
    let selected = selected(painting);
    if let Some(shape) = selected
        && let Some(centre) = centre(shape)
    {
        let at = beside(centre);
        let (white, plate) = (m::label(), painting.selection);
        label(&shape.name, at, white, plate, &mut taken, window, cx);
    }
    let white = m::label();
    if painting.entities {
        for shape in plan
            .shapes
            .iter()
            .filter(|shape| shape.label)
            .filter(|shape| Some(shape.entity.as_str()) != painting.selected.as_deref())
        {
            if let Some(centre) = centre(shape) {
                label(
                    &shape.name,
                    beside(centre),
                    white,
                    m::plate(),
                    &mut taken,
                    window,
                    cx,
                );
            }
        }
    }
    if painting.views {
        for view in plan.views.iter().filter(|view| view.label) {
            let eye = placed.at(view.eye[0], view.eye[1]);
            let at = point(eye.x + m::LABEL_EYE, eye.y);
            label(&view.name, at, white, m::plate(), &mut taken, window, cx);
        }
    }
}

fn paint_shape(shape: &PlanShape, placed: &Placement, window: &mut Window) {
    let alpha = if shape.hidden { m::HIDDEN } else { 1. };
    let color = scene_color(&shape.color, 0.).opacity(alpha);
    let edge = m::edge().opacity(m::edge().a * alpha);
    let scale = placed.scale;
    match shape.form {
        ShapeForm::Circle => {
            let (Some([x, z]), Some(r)) = (shape.at, shape.r) else {
                return;
            };
            let (at, radius) = (placed.at(x, z), px(r * scale).max(m::MIN_RADIUS));
            if shape.kind == "montagne" {
                // A mountain's foot: its outline only, past the ground.
                window.paint_quad(ring(
                    at,
                    radius,
                    m::MOUNTAIN,
                    color.opacity(m::MOUNTAIN_OPACITY),
                ));
            } else {
                window.paint_quad(disc(at, radius, color));
                window.paint_quad(ring(at, radius, m::EDGE, edge));
            }
        }
        ShapeForm::Polygon => {
            let points: Vec<_> = shape
                .points
                .iter()
                .map(|[x, z]| placed.at(*x, *z))
                .collect();
            if let Some(path) = polygon(&points) {
                window.paint_path(path, color);
            }
            if let Some(path) = polyline(&points, m::EDGE, true) {
                window.paint_path(path, edge);
            }
        }
        ShapeForm::Line => {
            let points: Vec<_> = shape
                .points
                .iter()
                .map(|[x, z]| placed.at(*x, *z))
                .collect();
            let width = px(shape.width.unwrap_or(1.) * scale).max(m::MIN_LINE);
            if let Some(path) = polyline(&points, width, false) {
                window.paint_path(path, color);
            }
            // Round joints: a disc at each point the line turns.
            for point in &points {
                window.paint_quad(disc(*point, width / 2., color));
            }
        }
        ShapeForm::Dots => {
            let radius = px(shape.r.unwrap_or(1.) * scale).max(m::MIN_LINE);
            for [x, z] in &shape.points {
                window.paint_quad(disc(placed.at(*x, *z), radius, color));
            }
        }
        ShapeForm::Other => {}
    }
}

fn paint_selection(shape: &PlanShape, placed: &Placement, color: Hsla, window: &mut Window) {
    let scale = placed.scale;
    match shape.form {
        ShapeForm::Circle => {
            if let (Some([x, z]), Some(r)) = (shape.at, shape.r) {
                let radius = px(r * scale).max(m::MIN_RADIUS) + m::SELECTION_GAP;
                window.paint_quad(ring(placed.at(x, z), radius, m::SELECTION, color));
            }
        }
        ShapeForm::Polygon => {
            let points: Vec<_> = shape
                .points
                .iter()
                .map(|[x, z]| placed.at(*x, *z))
                .collect();
            if let Some(path) = polyline(&points, m::SELECTION_OUTLINE, true) {
                window.paint_path(path, color);
            }
        }
        ShapeForm::Line => {
            let points: Vec<_> = shape
                .points
                .iter()
                .map(|[x, z]| placed.at(*x, *z))
                .collect();
            if let Some(path) = polyline(&points, m::SELECTION, false) {
                window.paint_path(path, color);
            }
        }
        ShapeForm::Dots => {
            let radius = px(shape.r.unwrap_or(1.) * scale).max(m::MIN_LINE) + m::SELECTION_GAP;
            for [x, z] in &shape.points {
                window.paint_quad(ring(placed.at(*x, *z), radius, m::SELECTION, color));
            }
        }
        ShapeForm::Other => {}
    }
}

/// A scale bar of a round length at the bottom left, and north at the
/// bottom right.
fn paint_scale(bounds: Bounds<Pixels>, placed: &Placement, window: &mut Window, cx: &mut App) {
    let least = m::SCALE_LEAST.as_f32();
    let metres = ROUND_LENGTHS
        .into_iter()
        .find(|metres| metres * placed.scale >= least)
        .unwrap_or(ROUND_LENGTHS[ROUND_LENGTHS.len() - 1]);
    let length = px(metres * placed.scale);
    let bottom = bounds.origin.y + bounds.size.height - m::SCALE_INSET;
    let left = bounds.origin.x + m::SCALE_INSET;
    let white = m::label();
    window.paint_quad(fill(
        Bounds::new(
            point(left, bottom - m::SCALE_BAR / 2.),
            size(length, m::SCALE_BAR),
        ),
        white,
    ));
    let mut taken = Vec::new();
    label(
        &format!("{metres} m"),
        point(left + length + m::LABEL_BESIDE, bottom),
        white,
        m::plate(),
        &mut taken,
        window,
        cx,
    );
    label(
        "N ↑",
        point(bounds.origin.x + bounds.size.width - m::NORTH_INSET, bottom),
        white,
        m::plate(),
        &mut taken,
        window,
        cx,
    );
}

/// What the Map draws the plan of: a study's data scene, or a zone of the
/// dedale from its graph.
#[derive(Clone, Copy, Debug)]
enum Target<'a> {
    Study(&'a str),
    /// A zone or a place, by its key (`<family>/<name>`) and its name.
    Place {
        key: &'a str,
        name: &'a str,
    },
}

impl<'a> Target<'a> {
    fn of(item: &'a Item) -> Option<Self> {
        match item {
            Item::Study(name) => Some(Self::Study(name)),
            Item::Zone(key) | Item::Place(key) => Some(Self::Place {
                key,
                name: key.rsplit('/').next().unwrap_or(key),
            }),
            _ => None,
        }
    }

    fn read(self, content: &Content) -> Option<&PlanRead> {
        match self {
            Self::Study(name) => content.plans.get(name),
            Self::Place { name, .. } => content.place_plans.get(name),
        }
    }
}

impl Shell {
    /// The entity selected on the Map of `target`: for a study, the
    /// Outliner's selection; for a zone, the Map's own.
    fn map_selected(&self, target: Target) -> Option<&str> {
        match target {
            Target::Study(name) => self.panel.selected_in(name),
            Target::Place { key, .. } => self.map.picked.get(key).map(String::as_str),
        }
    }

    /// The Map of the open item: a study's scene or a zone's graph.
    pub(super) fn map_view(
        &mut self,
        item: &Item,
        content: &Content,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(target) = Target::of(item) else {
            return self.viewport_note("viewport.map.empty", NO_TARGET, cx);
        };
        // What the plan is asked for: the scene's revision, the place's date.
        let asked = match target {
            Target::Study(name) => {
                let scene = content
                    .places
                    .get(name)
                    .and_then(|place| place.scene.ready().cloned());
                let rev = match scene {
                    Some(Some(scene)) => scene.rev.clone(),
                    Some(None) => {
                        return self.viewport_note(
                            "viewport.map.recipe",
                            "This study is a recipe, not a data scene: the Map has no plan to \
                             draw.",
                            cx,
                        );
                    }
                    None => {
                        return self.viewport_note("viewport.map.waiting", "Reading the scene", cx);
                    }
                };
                if let Some(library) = crate::library::global(cx) {
                    library.update(cx, |library, cx| library.want_plan(name, &rev, cx));
                }
                Some(rev)
            }
            Target::Place { key, name } => {
                let modified = content
                    .game_places
                    .ready()
                    .and_then(|places| {
                        places
                            .iter()
                            .find(|place| format!("{}/{}", place.family, place.name) == key)
                    })
                    .and_then(|place| place.modified)
                    .unwrap_or_default()
                    .to_string();
                if let Some(library) = crate::library::global(cx) {
                    library.update(cx, |library, cx| {
                        library.want_place_plan(name, &modified, cx)
                    });
                }
                None
            }
        };
        let read = target.read(content);
        let Some(plan) = read.and_then(|read| read.plan.ready()).cloned() else {
            if let Some(why) = read.and_then(|read| read.plan.failure()) {
                if why.contains(crate::library::NO_PLACE_PLAN) {
                    return self.viewport_note("viewport.map.none", NO_PLACE_PLAN, cx);
                }
                return self.viewport_note(
                    "viewport.map.failed",
                    "The plan could not be read: the core's log says why.",
                    cx,
                );
            }
            return self.viewport_note("viewport.map.waiting", "Reading the plan", cx);
        };
        let colors = cx.theme().colors;
        let selected = self.map_selected(target).map(str::to_string);
        let walker = match target {
            Target::Place { .. } => live::walker(&item.key(), cx),
            Target::Study(_) => None,
        };
        let painting = Painting {
            plan: plan.clone(),
            entities: self.map.entities,
            views: self.map.views,
            route: self.map.route,
            grid: self.map.grid,
            selected: selected.clone(),
            selection: colors.stage.link,
            walker,
            placed: self.map.placed.clone(),
        };
        let stale = asked.is_some_and(|rev| plan.rev != rev);
        // A zone has no Outliner: what is picked on its plan is named here.
        let picked = match target {
            Target::Place { .. } => selected
                .as_deref()
                .and_then(|id| plan.shapes.iter().find(|shape| shape.entity == id))
                .map(|shape| describe(shape, walked_now(&plan))),
            Target::Study(_) => None,
        };
        let header = format!(
            "Plan {}{}",
            plan.rev,
            if stale {
                ", the scene has moved on"
            } else {
                ""
            },
        );
        // A zone's route and stations, in a plate under the header.
        let measures = route_said(&plan).map(|said| {
            let unbuilt = match plan.views.iter().filter(|view| !view.built).count() {
                0 => String::new(),
                1 => ", 1 station not built".to_string(),
                n => format!(", {n} stations not built"),
            };
            let mut said = format!("{said}{unbuilt}");
            if let Some(first) = said.get_mut(0..1) {
                first.make_ascii_uppercase();
            }
            said
        });
        // Go there: while the zone's game runs and a place of it is picked.
        let go = match target {
            Target::Place { .. } => {
                let (places, picked) = self.map_go_facts(cx);
                picked.filter(|picked| places.contains(picked)).map(|_| {
                    Pill::new(GO, "Go there")
                        .runs(Command::MapGo, cx)
                        .on_click(cx.listener(|this, _, window, cx| {
                            let _ = this.run(Invocation::new(Command::MapGo), window, cx);
                        }))
                        .into_any_element()
                })
            }
            Target::Study(_) => None,
        };
        let chips: Vec<AnyElement> = MAP_LAYERS
            .into_iter()
            .map(|layer| {
                Pill::new(format!("{LAYERS}.{layer}"), layer_label(layer))
                    .selected(self.map.shows(layer))
                    .runs(Command::MapLayer, cx)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let pick = Invocation::new(Command::MapLayer).text("layer", layer);
                        let _ = this.run(pick, window, cx);
                    }))
                    .into_any_element()
            })
            .collect();
        let summary = format!(
            "{} entities, {} views, {}",
            plan.shapes.len(),
            plan.views.len(),
            plan.rev
        );
        div()
            .id(MAP)
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(m::backdrop())
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, cx| {
                        paint(bounds, &painting, window, cx);
                    },
                )
                .absolute()
                .inset_0(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.map_click(event.position, window, cx);
                }),
            )
            .child(
                // The header, and under it what is picked on a zone's plan
                // with Go there beside it.
                div()
                    .absolute()
                    .top(space::LG)
                    .left(space::LG)
                    // A press on what floats over the plan is its own: the Map
                    // under it would take it for bare ground and clear the pick
                    // before Go there's release.
                    .occlude()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(space::XS)
                    .child(
                        floating(cx)
                            .px(space::MD)
                            .py(space::XS)
                            .text_size(text::SMALL.0)
                            .line_height(text::SMALL.1)
                            .text_color(colors.text_secondary)
                            .child(header.clone())
                            .automation(Node::new(HEADER, Role::Status, header)),
                    )
                    .children(measures.map(|measures| {
                        floating(cx)
                            .px(space::MD)
                            .py(space::XS)
                            .text_size(text::SMALL.0)
                            .line_height(text::SMALL.1)
                            .text_color(colors.text_secondary)
                            .child(measures.clone())
                            .automation(Node::new(MEASURES, Role::Status, measures))
                    }))
                    .children(picked.map(|picked| {
                        div()
                            .flex()
                            .items_center()
                            .gap(space::XS)
                            .child(
                                floating(cx)
                                    .px(space::MD)
                                    .py(space::XS)
                                    .text_size(text::SMALL.0)
                                    .line_height(text::SMALL.1)
                                    .text_color(colors.text)
                                    .child(picked.clone())
                                    .automation(Node::new(PICKED, Role::Status, picked)),
                            )
                            .children(go.map(|go| floating(cx).p(space::XS).child(go)))
                    })),
            )
            .child(
                div()
                    .absolute()
                    .top(space::LG)
                    .right(space::LG)
                    .occlude()
                    .child(
                        floating(cx)
                            .p(space::XS)
                            .gap(space::XS)
                            .children(chips)
                            .automation(Node::new(LAYERS, Role::Region, "Layers")),
                    ),
            )
            .automation(Node::new(MAP, Role::Region, "Map").value(summary))
            .into_any_element()
    }

    /// A click on the plan: the entity under it is selected, in the
    /// Outliner for a study, on the Map for a zone; a click on bare ground
    /// clears the selection.
    fn map_click(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(placed) = self.map.placed.get() else {
            return;
        };
        if !self.map.entities {
            return;
        }
        let item = crate::navigation::current(cx);
        let Some(target) = Target::of(&item) else {
            return;
        };
        let content = crate::library::content(cx);
        let Some(plan) = target.read(&content).and_then(|read| read.plan.ready()) else {
            return;
        };
        // Six pixels of slack, in metres, so a thin path is caught.
        let slack = m::CLICK_SLACK.as_f32() / placed.scale;
        let hit = entity_at(plan, placed.metres(at), slack).map(|shape| shape.entity.clone());
        match target {
            Target::Study(study) => {
                let pick = match hit {
                    Some(entity) => Invocation::new(Command::OutlinerSelect).text("entity", entity),
                    // Bare ground: nothing selected any more, if anything was.
                    None if self.panel.selected_in(study).is_some() => {
                        Invocation::new(Command::OutlinerClear)
                    }
                    None => return,
                };
                let _ = self.run(pick, window, cx);
            }
            Target::Place { key, .. } => {
                match hit {
                    Some(entity) => self.map.picked.insert(key.to_string(), entity),
                    None => self.map.picked.remove(key),
                };
                cx.notify();
            }
        }
    }

    /// The places of the open zone the walker can be put on, by id, those
    /// the plan gives a height, while that zone's game runs; and the place
    /// picked on its Map.
    pub(super) fn map_go_facts(&self, cx: &App) -> (Vec<String>, Option<String>) {
        let item = crate::navigation::current(cx);
        let Some(target @ Target::Place { .. }) = Target::of(&item) else {
            return Default::default();
        };
        if live::facts(cx).running.as_deref() != Some(item.key().as_str()) {
            return Default::default();
        }
        let content = crate::library::content(cx);
        let Some(plan) = target.read(&content).and_then(|read| read.plan.ready()) else {
            return Default::default();
        };
        let places = plan
            .shapes
            .iter()
            .filter(|shape| go_feet(shape).is_some())
            .map(|shape| shape.entity.clone())
            .collect();
        (places, self.map_selected(target).map(str::to_string))
    }

    /// Puts the running game's walker on a place of the open zone, `place`
    /// or the one picked; the place is picked, so the header names it.
    pub(super) fn map_go(&mut self, place: Option<&str>, cx: &mut Context<Self>) {
        let item = crate::navigation::current(cx);
        let Some(target @ Target::Place { key, .. }) = Target::of(&item) else {
            return;
        };
        let Some(id) = place
            .map(str::to_string)
            .or_else(|| self.map_selected(target).map(str::to_string))
        else {
            return;
        };
        let content = crate::library::content(cx);
        let Some(plan) = target.read(&content).and_then(|read| read.plan.ready()) else {
            return;
        };
        let Some((feet, heading_deg)) = plan
            .shapes
            .iter()
            .find(|shape| shape.entity == id)
            .and_then(|shape| go_to(shape, plan))
        else {
            return;
        };
        self.map.picked.insert(key.to_string(), id);
        live::teleport(feet, heading_deg, cx);
    }

    /// The Map's state, as `state.get` reports it under `map`: its layers,
    /// and while it shows a plan, the plan's revision, where it lies in the
    /// window, each entity's centre there, logical pixels, and the entity
    /// selected on it.
    pub(super) fn map_state(&self, cx: &App) -> Value {
        let layers: Map<String, Value> = MAP_LAYERS
            .into_iter()
            .map(|layer| (layer.to_string(), json!(self.map.shows(layer))))
            .collect();
        let item = crate::navigation::current(cx);
        let shown = crate::navigation::viewport(cx) == crate::navigation::ViewportMode::Map;
        let content = crate::library::content(cx);
        let target = Target::of(&item).filter(|_| shown);
        let plan = target.and_then(|target| target.read(&content));
        let placed = self.map.placed.get().filter(|_| plan.is_some());
        let entities: Map<String, Value> = match (plan.and_then(|read| read.plan.ready()), placed) {
            (Some(plan), Some(placed)) => plan
                .shapes
                .iter()
                .filter_map(|shape| {
                    let (x, z) = centre(shape)?;
                    let at = placed.at(x, z);
                    Some((
                        shape.entity.clone(),
                        json!([at.x.as_f32().round(), at.y.as_f32().round()]),
                    ))
                })
                .collect(),
            _ => Map::new(),
        };
        json!({
            "layers": layers,
            "plan": plan.map(|read| json!({
                "asked": read.asked,
                "rev": read.plan.ready().map(|plan| plan.rev.clone()),
                "state": read.plan.key(),
            })),
            "placement": placed.map(|placed| json!({
                "left": placed.left.round(),
                "top": placed.top.round(),
                "scale": (placed.scale * 100.).round() / 100.,
            })),
            "entities": entities,
            "selected": target.and_then(|target| self.map_selected(target)),
            // The running game's walker: its feet, its heading, and where
            // the Map draws it in the window.
            "walker": live::walker(&item.key(), cx).filter(|_| shown).map(|walker| {
                let ((x, z), _) = walker_on_plan(walker);
                json!({
                    "feet": walker.feet,
                    "heading_deg": walker.heading_deg,
                    "at": placed.map(|placed| {
                        let at = placed.at(x, z);
                        json!([at.x.as_f32().round(), at.y.as_f32().round()])
                    }),
                })
            }),
        })
    }
}

/// Where the walker is asked to stand on a place: its centre, a little
/// above its height; none for a shape the plan gives no height.
fn go_feet(shape: &PlanShape) -> Option<[f32; 3]> {
    let (x, z) = centre(shape)?;
    Some([x, shape.height? + GO_ABOVE, z])
}

/// Where the walker goes on a place, and where it looks: at the game's
/// station of the same id when the zone has one, its eye and the way it
/// looks, so the walker sees what the station frames; else at the place's
/// centre, keeping its heading.
fn go_to(shape: &PlanShape, plan: &Plan) -> Option<([f32; 3], Option<f32>)> {
    let [x, y, z] = go_feet(shape)?;
    let Some(view) = plan.views.iter().find(|view| view.name == shape.entity) else {
        return Some(([x, y, z], None));
    };
    let [ex, ez] = view.eye;
    let (dx, dz) = (view.target[0] - ex, view.target[1] - ez);
    // The camera looks down -z turned by its heading: (-sin, -cos).
    let heading = (-dx).atan2(-dz).to_degrees();
    Some(([ex, y, ez], Some(heading)))
}

/// A picked shape of a zone, as the plate under the header names it: "Recette, room,
/// 14 m"; a link with its walked length, its rise and its gesture:
/// "pas-de-la-chevre, cleft, secondary route, 64.1 m, -12.6 m, Open the
/// hurdle".
fn describe(shape: &PlanShape, walked: bool) -> String {
    let name = if shape.name.is_empty() {
        &shape.entity
    } else {
        &shape.name
    };
    let mut parts = vec![name.to_string(), shape.kind.clone()];
    match shape.route.as_deref() {
        Some("main") => parts.push("main route".into()),
        Some("secondary") => parts.push("secondary route".into()),
        _ => {}
    }
    if let Some(length) = shape.length_m {
        parts.push(format!("{} m", metres(length)));
        if let Some(rise) = shape.rise_m.filter(|rise| rise.abs() >= 0.05) {
            parts.push(format!(
                "{}{} m",
                if rise > 0. { "+" } else { "" },
                metres(rise)
            ));
        }
        // What the built place walks of it, or what the walker may cut it
        // to before it is built.
        match (walked, shape.walked_m, shape.shortcut_m) {
            (true, Some(walked), _) => parts.push(format!("walked {} m", metres(walked))),
            (_, _, Some(cut)) => parts.push(format!("may be cut to {} m", metres(cut))),
            _ => {}
        }
    } else if let Some(height) = shape.height {
        parts.push(format!("{} m", metres(height)));
    }
    if let Some(gesture) = shape.gesture.as_ref().filter(|gesture| **gesture != *name) {
        parts.push(gesture.clone());
    }
    parts.join(", ")
}

/// A length said to the decimetre, without a trailing ".0".
fn metres(value: f32) -> String {
    let rounded = (value * 10.).round() / 10.;
    if rounded.fract() == 0. {
        format!("{rounded:.0}")
    } else {
        format!("{rounded:.1}")
    }
}

/// A zone's main route summed, as the header says it: "main route 141.6 m,
/// climbs 23.4 m", and the built place's route when it was built from the
/// zone as it is: "walked 204.3 m".
fn route_said(plan: &Plan) -> Option<String> {
    let main = plan.routes.get("main")?;
    let walked = plan
        .walked
        .as_ref()
        .filter(|walked| walked.current)
        .and_then(|walked| walked.route_m)
        .map(|route| format!(", walked {} m", metres(route)))
        .unwrap_or_default();
    Some(format!(
        "main route {} m, climbs {} m{walked}",
        metres(main.length_m),
        metres(main.climb_m)
    ))
}

/// Whether the plan's walked lengths come from a place built from the zone
/// as it is.
fn walked_now(plan: &Plan) -> bool {
    plan.walked.as_ref().is_some_and(|walked| walked.current)
}

const NO_TARGET: &str = "The Map draws the plan of a study's scene or of a zone.";
const NO_PLACE_PLAN: &str = "This place has no plan: the Map draws the zones of the dedale, from \
                             their zone.json. Walk it in Live.";

#[cfg(test)]
mod tests {
    use super::{entity_at, go_to, hits, make_room, walker_on_plan};

    #[test]
    fn going_to_a_place_with_a_station_takes_its_eye_and_heading() {
        let mut place = shape(ShapeForm::Circle, "recette", "room");
        place.at = Some([-26., -8.]);
        place.r = Some(3.);
        place.height = Some(14.);
        let mut plan: Plan = serde_json::from_value(serde_json::json!({
            "name": "c-mine", "rev": "zone_0", "extent": [-70., 70., -70., 70.],
            "ground": { "x0": -70., "z0": -70., "step": 2., "cols": 0, "rows": 0, "cells": [] },
        }))
        .unwrap();
        // No station: the place's centre, half a metre up, the heading kept.
        assert_eq!(go_to(&place, &plan), Some(([-26., 14.5, -8.], None)));
        // A station looking east (heading -90) from beside the centre.
        plan.views.push(
            serde_json::from_value(serde_json::json!({
                "name": "recette", "eye": [-25., -7.], "target": [-1., -7.],
                "half_angle": 0.9, "reach": 24.,
            }))
            .unwrap(),
        );
        let (feet, heading) = go_to(&place, &plan).unwrap();
        assert_eq!(feet, [-25., 14.5, -7.]);
        assert!((heading.unwrap() + 90.).abs() < 1e-3, "{heading:?}");
    }
    use crate::shell::live::Walker;

    #[test]
    fn the_walker_looks_down_minus_z_turned_by_its_heading() {
        let walker = |heading_deg| Walker {
            feet: [3., 16., -4.],
            heading_deg,
        };
        let ((x, z), (dx, dz)) = walker_on_plan(walker(0.));
        assert_eq!((x, z), (3., -4.));
        // Heading 0 looks north, up the plan; 90 degrees looks west.
        assert!(dx.abs() < 1e-6 && (dz + 1.).abs() < 1e-6);
        let (_, (dx, dz)) = walker_on_plan(walker(90.));
        assert!((dx + 1.).abs() < 1e-6 && dz.abs() < 1e-6);
    }
    use gpui_kit::{Bounds, point, px, size};
    use service::model::{Plan, PlanGround, PlanShape, ShapeForm};

    #[test]
    fn a_name_moves_down_past_the_names_it_would_cover() {
        let plate = |x: f32, y: f32| Bounds::new(point(px(x), px(y)), size(px(80.), px(17.)));
        let gap = px(2.);
        // Alone, or beside another: it stays.
        assert_eq!(make_room(plate(0., 0.), &[], gap), px(0.));
        assert_eq!(make_room(plate(0., 0.), &[plate(100., 0.)], gap), px(0.));
        // Over one: just below it.
        assert_eq!(make_room(plate(0., 0.), &[plate(40., 5.)], gap), px(24.));
        // Below that one lies another: past both.
        let taken = [plate(40., 5.), plate(20., 30.)];
        assert_eq!(make_room(plate(0., 0.), &taken, gap), px(49.));
    }

    fn shape(form: ShapeForm, entity: &str, kind: &str) -> PlanShape {
        PlanShape {
            form,
            entity: entity.into(),
            name: entity.into(),
            kind: kind.into(),
            layer: 0,
            color: "#808080".into(),
            hidden: false,
            repoussoir: false,
            at: None,
            r: None,
            points: Vec::new(),
            width: None,
            label: false,
            route: None,
            height: None,
            length_m: None,
            rise_m: None,
            lock: None,
            gesture: None,
            shortcut_m: None,
            walked_m: None,
        }
    }

    #[test]
    fn a_picked_link_says_its_length_rise_and_gesture() {
        let mut link = shape(ShapeForm::Line, "pas-de-la-chevre", "cleft");
        link.route = Some("secondary".into());
        link.length_m = Some(64.1);
        link.rise_m = Some(-12.6);
        link.gesture = Some("Open the hurdle".into());
        assert_eq!(
            super::describe(&link, false),
            "pas-de-la-chevre, cleft, secondary route, 64.1 m, -12.6 m, Open the hurdle"
        );
        // A flat link says no rise; a place says its height.
        link.rise_m = Some(0.01);
        link.gesture = None;
        link.length_m = Some(11.0);
        assert_eq!(
            super::describe(&link, false),
            "pas-de-la-chevre, cleft, secondary route, 11 m"
        );
        let mut place = shape(ShapeForm::Circle, "recette", "room");
        place.name = "Recette".into();
        place.height = Some(14.);
        assert_eq!(super::describe(&place, false), "Recette, room, 14 m");
        // A gesture named by its prompt does not say it twice.
        let mut gesture = shape(ShapeForm::Circle, "geste-pas-de-la-chevre", "geste");
        gesture.name = "Open the hurdle".into();
        gesture.gesture = Some("Open the hurdle".into());
        gesture.height = Some(13.2);
        assert_eq!(
            super::describe(&gesture, false),
            "Open the hurdle, geste, 13.2 m"
        );
        // Before building, a link the walker may cut says so; once a place
        // is built from the zone as it is, what it walks of it.
        let mut ramp = shape(ShapeForm::Line, "rampe-des-bergers", "path");
        ramp.length_m = Some(47.6);
        ramp.shortcut_m = Some(26.4);
        ramp.walked_m = Some(36.2);
        assert_eq!(
            super::describe(&ramp, false),
            "rampe-des-bergers, path, 47.6 m, may be cut to 26.4 m"
        );
        assert_eq!(
            super::describe(&ramp, true),
            "rampe-des-bergers, path, 47.6 m, walked 36.2 m"
        );
    }

    #[test]
    fn a_click_finds_the_topmost_entity_never_a_mountain() {
        let mut mountain = shape(ShapeForm::Circle, "colline", "montagne");
        mountain.at = Some([0., 0.]);
        mountain.r = Some(100.);
        let mut house = shape(ShapeForm::Polygon, "logis", "maison");
        house.points = vec![[-3., -2.], [3., -2.], [3., 2.], [-3., 2.]];
        let mut path = shape(ShapeForm::Line, "chemin", "chemin");
        path.points = vec![[-10., 10.], [10., 10.]];
        path.width = Some(1.6);
        let mut tree = shape(ShapeForm::Circle, "noyer", "feuillu");
        tree.at = Some([2., 1.]);
        tree.r = Some(2.);
        let plan = Plan {
            name: "v".into(),
            title: String::new(),
            rev: "rev_0".into(),
            extent: [-20., 20., -20., 20.],
            ground: PlanGround {
                x0: -20.,
                z0: -20.,
                step: 2.,
                cols: 0,
                rows: 0,
                cells: Vec::new(),
            },
            shapes: vec![mountain, path, house, tree],
            views: Vec::new(),
            lamps: Vec::new(),
            warnings: Vec::new(),
            routes: Default::default(),
            walked: None,
        };
        let at = |x, z| entity_at(&plan, (x, z), 0.5).map(|shape| shape.entity.as_str());
        // The tree's crown overhangs the house: the crown is on top.
        assert_eq!(at(2.5, 1.5), Some("noyer"));
        assert_eq!(at(-2., -1.), Some("logis"));
        assert_eq!(at(0., 10.6), Some("chemin"));
        assert_eq!(at(0., 11.5), None);
        assert_eq!(at(15., -15.), None);
        assert!(hits(&plan.shapes[0], (15., -15.), 0.5));
    }
}
