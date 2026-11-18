//! Scrolling beat grid: upcoming notes approach the "now" line from the right; played
//! notes are drawn over their targets in their grade colour as they pass. Optionally a
//! live score sits above the grid, and the input's spectral waveform above or below it,
//! all on the same time axis.
//!
//! A tier-1 [`View`]: no state, and nothing to emit yet. It has no `input.rs`: the only
//! input is hovering a played note, which shows its loudness.
//!
//! - `theme.rs`: how it looks, built from the tokens.
//! - `layout.rs`: where things go (pure, tested).
//! - `paint.rs`: drawing only.

mod layout;
mod paint;
mod theme;

use std::convert::Infallible;

use bg_audio::TimedBin;
use bg_core::harmony::Scale;
use bg_core::score::ScoreChord;
use bg_core::{BarPlan, Matcher};
use egui::{Sense, Ui};

use crate::kit::{Emit, View};
use crate::view::WavePrefs;
use crate::widgets::score::StaffLayout;

pub use layout::{Layout, layout, span};
pub use theme::{BarTheme, ChordTheme, Metrics, NoteTheme, Theme, WaveTheme};

/// The beat grid. Show it with [`crate::kit::show`].
pub struct Beatgrid;

pub struct Props<'a> {
    pub now: f64,
    pub bars: &'a [BarPlan],
    pub matcher: &'a Matcher,
    /// Grid subdivision drawn between beats.
    pub steps_per_beat: u32,
    /// Visible span in bars before / after the now line.
    pub bars_behind: f64,
    pub bars_ahead: f64,
    /// Optional chord band: (start, end, label) spans drawn along the top.
    pub chords: &'a [(f64, f64, String)],
    /// Show the played notes as a score above the grid.
    pub score: Option<LiveScore<'a>>,
    /// Height of the note lane. The grid adds its header, chord band and footer (from
    /// the theme) around it, so it grows with the text size.
    pub lane_height: f32,
    /// Divides the visible span (larger = zoomed in, so notes move slower).
    pub zoom: f64,
    /// The input's waveform and the notes' loudness. The strip shows if
    /// `prefs.show`; the meters by the notes follow `prefs.level_meters` either way.
    pub wave: Option<LiveWave<'a>>,
}

/// The waveform strip: the input's level bins and how to show them.
#[derive(Clone, Copy)]
pub struct LiveWave<'a> {
    /// Time-sorted; only those in view are needed.
    pub bins: &'a [TimedBin],
    pub prefs: &'a WavePrefs,
}

/// What the live score needs beyond the grid's own data.
#[derive(Clone, Copy)]
pub struct LiveScore<'a> {
    pub chords: &'a [ScoreChord],
    pub scale: Option<Scale>,
    /// Reference tuning, in Hz.
    pub a4: f32,
    /// Distance between staff lines.
    pub size: f32,
    /// Notes to play, (time, MIDI note): those after now are shown ahead of the playhead.
    pub targets: &'a [(f64, i32)],
}

impl LiveScore<'_> {
    /// A fixed range, so the grid doesn't jump as notes come and go. It covers a
    /// five-string's low B and the 12th fret of the G string.
    pub fn layout(&self) -> StaffLayout {
        StaffLayout {
            spacing: self.size,
            lo: -5,
            hi: 14,
            labels: false,
        }
    }
}

impl View for Beatgrid {
    type Props<'a> = Props<'a>;
    type Theme = Theme;
    type Emission = Infallible;

    fn view(props: &Props, theme: &Theme, ui: &mut Ui, _out: &mut Emit<Infallible>) {
        let size = layout::size(props, &theme.metrics, ui.available_width());
        let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
        if !ui.is_rect_visible(rect) {
            return;
        }
        let l = layout(props, &theme.metrics, rect);
        paint::paint(ui.painter(), props, theme, &l);
        if let Some(pos) = resp.hover_pos()
            && let Some(i) = layout::note_at(props, &l, pos)
        {
            let p = &props.matcher.played[i];
            let reference = props.matcher.level_reference();
            resp.on_hover_ui_at_pointer(|ui| {
                ui.label(level_text(p.level_db, reference));
            });
        }
    }
}

/// A played note's loudness for its tooltip: relative to the session's median, then in
/// dBFS.
pub fn level_text(level_db: Option<f32>, reference: Option<f32>) -> String {
    match (level_db, reference) {
        (Some(l), Some(r)) => format!("{:+.1} dB from the median ({l:.1} dBFS)", l - r),
        (Some(l), None) => format!("{l:.1} dBFS"),
        (None, _) => "Loudness not measured yet".to_owned(),
    }
}
