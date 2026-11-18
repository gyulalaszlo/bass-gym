//! The beat grid's waveform data, shared by the exercises: the running session's level
//! bins in view, or the finished recording's.

use bg_audio::{AudioEngine, TimedBin};
use bg_ui::recording::SessionCapture;
use bg_ui::views::beatgrid;

use crate::timing_session::{SharedTiming, lock};

/// The running session's level bins behind `now`, with the beat grid's span (`behind`
/// bars, `zoom`). Read once a frame by `sync`.
pub fn fetch(
    engine: &AudioEngine,
    shared: &SharedTiming,
    now: f64,
    behind: f64,
    zoom: f64,
) -> Vec<TimedBin> {
    let (t0, _) = beatgrid::span(&lock(shared).bars, now, behind, 0.0, zoom);
    let mut out = Vec::new();
    engine.live_levels(t0, now + 0.05, &mut out);
    out
}

/// What the grid shows: the live bins while running, else the last recording's.
pub fn shown<'a>(
    running: bool,
    live: &'a [TimedBin],
    capture: &'a SessionCapture,
) -> &'a [TimedBin] {
    if running {
        live
    } else {
        capture.recording().map_or(&[], |r| r.levels.bins())
    }
}
