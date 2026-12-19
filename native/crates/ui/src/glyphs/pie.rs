//! The effort pie (ICO-17, CHP-25): one sector per effort level a model
//! offers, filled up to the chosen level.
//!
//! Drawn on an 11 unit grid at 7.5 px. The first sector starts at twelve
//! o'clock and they follow clockwise. Each sector is pushed out along its
//! middle by `0.55 / sin(span / 2)` and its radius shortened by the same, so
//! neighbours keep a parallel gap of 1.1 units from rim to centre and the
//! whole stays round. One level is a full disc. A level beyond the chosen
//! one is drawn at 0.34 of the ink. The geometry is ours, from that formula.

use crate::tokens::mark;
use gpui_kit::{App, Hsla, IntoElement, Pixels, RenderOnce, Styled as _, Window, svg};
use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// The drawn size, the reference's 7.5 px ([`mark::PIE`]).
pub const SIZE: Pixels = mark::PIE;
/// The grid the pie is drawn on, in units.
pub const GRID: f32 = 11.;
/// The space between two sectors, in units.
pub const GAP: f32 = 1.1;
/// How strong a level beyond the chosen one is.
pub const UNFILLED: f32 = 0.34;

const CENTRE: f32 = GRID / 2.;

/// One sector of the pie, in grid units. Angles are in radians, clockwise
/// from twelve o'clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sector {
    pub apex: (f32, f32),
    pub radius: f32,
    pub start: f32,
    pub end: f32,
    pub filled: bool,
}

/// The point at `distance` from `origin` in the direction `angle`.
fn toward(origin: (f32, f32), angle: f32, distance: f32) -> (f32, f32) {
    (
        origin.0 + distance * angle.sin(),
        origin.1 - distance * angle.cos(),
    )
}

/// The sectors of a pie with `levels` levels, `filled` of them chosen.
pub fn sectors(levels: usize, filled: usize) -> Vec<Sector> {
    let span = TAU / levels.max(1) as f32;
    (0..levels)
        .map(|index| {
            let start = span * index as f32;
            let push = if levels == 1 {
                0.
            } else {
                GAP / 2. / (span / 2.).sin()
            };
            Sector {
                apex: toward((CENTRE, CENTRE), start + span / 2., push),
                radius: CENTRE - push,
                start,
                end: start + span,
                filled: index < filled,
            }
        })
        .collect()
}

fn number(value: f32) -> String {
    crate::icon::document::number(value)
}

/// The SVG document of a pie drawn `size` wide.
pub fn document(levels: usize, filled: usize, size: Pixels) -> String {
    let side = number(size.as_f32());
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{side}\" height=\"{side}\" \
         viewBox=\"0 0 {grid} {grid}\">",
        grid = number(GRID),
    );
    for sector in sectors(levels, filled) {
        let opacity = if sector.filled {
            String::new()
        } else {
            format!(" fill-opacity=\"{}\"", number(UNFILLED))
        };
        if levels == 1 {
            out.push_str(&format!(
                "<circle cx=\"{c}\" cy=\"{c}\" r=\"{c}\"{opacity}/>",
                c = number(CENTRE),
            ));
            continue;
        }
        let (from, to) = (
            toward(sector.apex, sector.start, sector.radius),
            toward(sector.apex, sector.end, sector.radius),
        );
        let large = u8::from(sector.end - sector.start > PI + 0.0001);
        out.push_str(&format!(
            "<path d=\"M{} {}L{} {}A{r} {r} 0 {large} 1 {} {}Z\"{opacity}/>",
            number(sector.apex.0),
            number(sector.apex.1),
            number(from.0),
            number(from.1),
            number(to.0),
            number(to.1),
            r = number(sector.radius),
        ));
    }
    out.push_str("</svg>");
    out
}

/// Levels, chosen levels and the drawn size's bits.
type Key = (usize, usize, u32);

thread_local! {
    static DOCUMENTS: RefCell<HashMap<Key, Arc<[u8]>>> = RefCell::default();
}

fn cached(levels: usize, filled: usize, size: Pixels) -> Arc<[u8]> {
    DOCUMENTS.with(|documents| {
        documents
            .borrow_mut()
            .entry((levels, filled, size.as_f32().to_bits()))
            .or_insert_with(|| Arc::from(document(levels, filled, size).into_bytes()))
            .clone()
    })
}

/// The pie of a model's effort levels, in the ink of its provider or the
/// text colour.
#[derive(IntoElement)]
pub struct EffortPie {
    levels: usize,
    filled: usize,
    color: Hsla,
    size: Pixels,
}

impl EffortPie {
    /// `filled` is the position of the chosen level in the model's ordered
    /// levels, counting from one; it is capped at `levels`.
    pub fn new(levels: usize, filled: usize, color: Hsla) -> Self {
        Self {
            levels,
            filled: filled.min(levels),
            color,
            size: SIZE,
        }
    }

    /// Another drawn size, such as the pie scaled up inside a larger mark.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for EffortPie {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        svg()
            .data(&cached(self.levels, self.filled, self.size))
            .size(self.size)
            .flex_none()
            .text_color(self.color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.001
    }

    fn length(point: (f32, f32)) -> f32 {
        ((point.0 - CENTRE).powi(2) + (point.1 - CENTRE).powi(2)).sqrt()
    }

    #[test]
    fn the_worked_values_of_the_reference_hold() {
        for (levels, push, radius) in [
            (2, 0.55, 4.95),
            (3, 0.635, 4.865),
            (4, 0.778, 4.722),
            (5, 0.936, 4.564),
            (6, 1.1, 4.4),
        ] {
            for sector in sectors(levels, 0) {
                assert!((length(sector.apex) - push).abs() < 0.0006, "{levels}");
                assert!((sector.radius - radius).abs() < 0.0006, "{levels}");
            }
        }
        let one = sectors(1, 1);
        assert_eq!(one.len(), 1);
        assert!(close(one[0].radius, CENTRE) && close(length(one[0].apex), 0.));
    }

    #[test]
    fn neighbours_keep_a_parallel_gap_and_the_rim_stays_round() {
        for levels in 2..=8 {
            let pie = sectors(levels, 0);
            for (index, sector) in pie.iter().enumerate() {
                // The far point on the middle line touches the full circle.
                let middle = (sector.start + sector.end) / 2.;
                assert!(close(
                    length(toward(sector.apex, middle, sector.radius)),
                    CENTRE
                ));
                // The edges either side of a boundary are parallel lines GAP apart.
                let next = &pie[(index + 1) % levels];
                let boundary = sector.end;
                let (dx, dy) = (next.apex.0 - sector.apex.0, next.apex.1 - sector.apex.1);
                let across = (dx * -boundary.cos() - dy * boundary.sin()).abs();
                assert!(close(across, GAP), "{levels} levels: {across}");
            }
        }
    }

    #[test]
    fn the_first_sector_starts_at_twelve_and_the_chosen_ones_lead() {
        let pie = sectors(4, 2);
        assert!(close(pie[0].start, 0.));
        // Clockwise: the first sector's apex leans to the upper right.
        assert!(pie[0].apex.0 > CENTRE && pie[0].apex.1 < CENTRE);
        let filled: Vec<bool> = pie.iter().map(|sector| sector.filled).collect();
        assert_eq!(filled, [true, true, false, false]);
        assert_eq!(EffortPie::new(3, 7, Hsla::default()).filled, 3);
    }

    #[test]
    fn the_document_marks_the_unchosen_levels() {
        let document = document(3, 1, SIZE);
        assert!(document.starts_with("<svg") && document.ends_with("</svg>"));
        assert!(document.contains("width=\"7.5\" height=\"7.5\" viewBox=\"0 0 11 11\""));
        let larger = super::document(3, 1, gpui_kit::px(14.));
        assert!(larger.contains("width=\"14\" height=\"14\""));
        assert_eq!(document.matches("<path").count(), 3);
        assert_eq!(document.matches("fill-opacity=\"0.34\"").count(), 2);
        assert_eq!(super::document(1, 0, SIZE).matches("<circle").count(), 1);
        assert_eq!(super::document(0, 0, SIZE).matches("<path").count(), 0);
    }
}
