//! What `perf.sample` reports: the time real frames take, list sizes and the
//! process's memory.
//!
//! A frame's time runs from the start of the window's render to the end of
//! its paint, measured by the shell itself: the work the interface does on
//! its thread for that frame, without the GPU's presentation. Only frames
//! the window actually draws count.

use super::{events, settle};
use gpui_kit::{App, Bounds, Global, IntoElement, Pixels, Styled as _, Window, canvas};
use std::collections::{HashMap, VecDeque};
use std::time::Instant;

/// Frame times kept per window; older ones are dropped.
const KEPT: usize = 50_000;

struct Log {
    started: Option<Instant>,
    period_start: Instant,
    durations_ms: VecDeque<f64>,
}

/// Frame times of every window, since launch or the last reset.
pub struct Frames {
    launched: Instant,
    windows: HashMap<u64, Log>,
}

impl Default for Frames {
    fn default() -> Self {
        Self {
            launched: Instant::now(),
            windows: HashMap::new(),
        }
    }
}

impl Global for Frames {}

impl Frames {
    fn log(&mut self, window: u64) -> &mut Log {
        self.windows.entry(window).or_insert_with(|| Log {
            started: None,
            period_start: Instant::now(),
            durations_ms: VecDeque::new(),
        })
    }

    /// The frame times of a window's measurement period, how long that
    /// period is, and the time since launch, all in milliseconds; `reset`
    /// starts a new period.
    pub fn sample(&mut self, window: u64, reset: bool) -> (Vec<f64>, u64, u64) {
        let uptime = self.launched.elapsed().as_millis() as u64;
        let log = self.log(window);
        let durations: Vec<f64> = log.durations_ms.iter().copied().collect();
        let period = log.period_start.elapsed().as_millis() as u64;
        if reset {
            log.durations_ms.clear();
            log.period_start = Instant::now();
        }
        (durations, period, uptime)
    }
}

/// Marks the start of a window's frame. The shell calls it first in its render.
pub fn frame_started(window: &Window, cx: &mut App) {
    let id = super::windows::window_id(window.window_handle());
    cx.default_global::<Frames>().log(id).started = Some(Instant::now());
}

/// An element that paints nothing, ends the frame's measurement and wakes
/// the inputs waiting for the frame. The shell adds it last, so it paints
/// after everything else.
pub fn frame_probe() -> impl IntoElement {
    canvas(
        |_: Bounds<Pixels>, _: &mut Window, _: &mut App| {},
        |_: Bounds<Pixels>, _: (), window: &mut Window, cx: &mut App| {
            let id = super::windows::window_id(window.window_handle());
            let log = cx.default_global::<Frames>().log(id);
            if let Some(started) = log.started.take() {
                if log.durations_ms.len() == KEPT {
                    log.durations_ms.pop_front();
                }
                log.durations_ms
                    .push_back(started.elapsed().as_secs_f64() * 1000.);
            }
            events::frame_painted(window, cx);
            settle::painted(window, cx);
        },
    )
    .absolute()
    .size_0()
}

/// The process's memory: its working set and its private commit.
#[cfg(windows)]
pub fn memory() -> control::api::Memory {
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut counters = PROCESS_MEMORY_COUNTERS_EX {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    // SAFETY: the pseudo handle of this process, and a counters structure of
    // the size its `cb` field states, which the call fills.
    let read = unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut counters as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS,
            counters.cb,
        )
    } != 0;
    if !read {
        return control::api::Memory::default();
    }
    control::api::Memory {
        resident_bytes: Some(counters.WorkingSetSize as u64),
        private_bytes: Some(counters.PrivateUsage as u64),
    }
}

#[cfg(not(windows))]
pub fn memory() -> control::api::Memory {
    control::api::Memory::default()
}

#[cfg(test)]
mod tests {
    use super::Frames;

    #[test]
    fn a_sample_reads_the_period_and_a_reset_starts_a_new_one() {
        let mut frames = Frames::default();
        frames.log(1).durations_ms.extend([4., 6.]);
        let (durations, _, _) = frames.sample(1, true);
        assert_eq!(durations, [4., 6.]);
        assert!(frames.sample(1, false).0.is_empty());
        assert!(
            frames.sample(2, false).0.is_empty(),
            "another window has its own"
        );
    }

    #[test]
    fn the_process_reports_its_memory() {
        let memory = super::memory();
        if cfg!(windows) {
            assert!(memory.resident_bytes.unwrap() > 0);
            assert!(memory.private_bytes.unwrap() > 0);
        }
    }
}
