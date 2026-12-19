//! How the keyboard moves through a segmented control: rules on plain data,
//! tested without a window.
//!
//! The control is one tab stop (PRM-44): the segment that holds the keyboard,
//! else the selected one, else the first that can be chosen. Right and Down
//! move to the next segment that can be chosen, Left and Up to the previous
//! one, wrapping at both ends; Home and End jump to the first and the last.
//! Disabled segments are skipped and never take the keyboard.

/// A move of the keyboard, and of the selection with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Next,
    Previous,
    First,
    Last,
}

/// The segment that is the control's one tab stop, given which segments can
/// be chosen, the selected one and the one holding the keyboard.
pub fn stop(enabled: &[bool], selected: Option<usize>, focused: Option<usize>) -> Option<usize> {
    let can = |index: &usize| enabled.get(*index).copied().unwrap_or(false);
    focused
        .filter(can)
        .or_else(|| selected.filter(can))
        .or_else(|| enabled.iter().position(|enabled| *enabled))
}

/// Where `step` goes from `from`, over the segments that can be chosen.
/// From nowhere, Next starts at the first and Previous at the last. `None`
/// when no segment can be chosen.
pub fn step(enabled: &[bool], from: Option<usize>, step: Step) -> Option<usize> {
    let reachable: Vec<usize> = (0..enabled.len()).filter(|&i| enabled[i]).collect();
    let (&first, &last) = (reachable.first()?, reachable.last()?);
    Some(match (step, from) {
        (Step::First, _) | (Step::Next, None) => first,
        (Step::Last, _) | (Step::Previous, None) => last,
        (Step::Next, Some(from)) => reachable
            .iter()
            .copied()
            .find(|&i| i > from)
            .unwrap_or(first),
        (Step::Previous, Some(from)) => reachable
            .iter()
            .rev()
            .copied()
            .find(|&i| i < from)
            .unwrap_or(last),
    })
}

/// How far a track scrolled by `scrolled` (zero or more) must scroll so that
/// the segment from `left` to `left + width` shows in its `view`, all in
/// logical pixels along the track's content: as little as it can, so a
/// segment already in view leaves the track where it is.
pub fn reveal(scrolled: f32, view: f32, left: f32, width: f32) -> f32 {
    if left < scrolled {
        left
    } else if left + width > scrolled + view {
        (left + width - view).min(left)
    } else {
        scrolled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four segments, the third disabled.
    const FOUR: [bool; 4] = [true, true, false, true];

    #[test]
    fn the_stop_is_the_focused_then_the_selected_then_the_first_segment() {
        assert_eq!(stop(&FOUR, Some(1), Some(3)), Some(3));
        assert_eq!(stop(&FOUR, Some(1), None), Some(1));
        // Unanswered: nothing selected, the first segment takes the stop.
        assert_eq!(stop(&FOUR, None, None), Some(0));
        // A disabled selection never takes the keyboard.
        assert_eq!(stop(&FOUR, Some(2), None), Some(0));
        assert_eq!(stop(&[false, true], None, None), Some(1));
        assert_eq!(stop(&[false, false], Some(0), None), None);
        assert_eq!(stop(&[], None, None), None);
        // Out of range, as when the segments changed under the keyboard.
        assert_eq!(stop(&FOUR, Some(9), Some(7)), Some(0));
    }

    #[test]
    fn arrows_skip_disabled_segments_and_wrap() {
        let at = |from, by| step(&FOUR, from, by);
        assert_eq!(at(Some(0), Step::Next), Some(1));
        assert_eq!(at(Some(1), Step::Next), Some(3), "the third is disabled");
        assert_eq!(at(Some(3), Step::Next), Some(0), "wraps at the end");
        assert_eq!(at(Some(0), Step::Previous), Some(3), "wraps at the start");
        assert_eq!(at(Some(3), Step::Previous), Some(1));
        assert_eq!(at(None, Step::Next), Some(0));
        assert_eq!(at(None, Step::Previous), Some(3));
        // A disabled segment holding the keyboard still steps from its place.
        assert_eq!(at(Some(2), Step::Next), Some(3));
        assert_eq!(at(Some(2), Step::Previous), Some(1));
    }

    #[test]
    fn home_and_end_reach_the_ends_that_can_be_chosen() {
        let ends = [false, true, true, false];
        assert_eq!(step(&ends, Some(2), Step::First), Some(1));
        assert_eq!(step(&ends, Some(1), Step::Last), Some(2));
        assert_eq!(step(&[false, false], Some(0), Step::Next), None);
        assert_eq!(step(&[], None, Step::First), None);
    }

    #[test]
    fn a_segment_out_of_view_scrolls_in_by_the_least_distance() {
        // A 100 px view over a longer track, scrolled by 50.
        assert_eq!(reveal(50., 100., 60., 30.), 50., "already in view");
        assert_eq!(reveal(50., 100., 20., 30.), 20., "before the view");
        assert_eq!(reveal(50., 100., 140., 30.), 70., "after the view");
        // A segment wider than the view shows its start.
        assert_eq!(reveal(0., 100., 140., 160.), 140.);
        assert_eq!(reveal(0., 100., 0., 40.), 0.);
    }
}
