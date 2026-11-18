//! View preferences shared by all exercises: beat grid zoom and the live performance
//! indicator. Stored in the settings (not in presets), so changing them never marks a
//! preset as modified.

use serde::{Deserialize, Serialize};

/// Beat grid zoom levels, as a divisor of the visible span (larger = zoomed in, so notes
/// move slower).
pub const ZOOM_STEPS: [f64; 5] = [0.5, 0.75, 1.0, 1.5, 2.0];
/// Range of the score sizes: the distance between staff lines.
pub const SCORE_SIZE_RANGE: std::ops::RangeInclusive<f32> = 6.0..=24.0;
/// Index of the 1:1 zoom in [`ZOOM_STEPS`].
pub const ZOOM_DEFAULT: usize = 2;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewPrefs {
    /// Index into [`ZOOM_STEPS`].
    pub grid_zoom: usize,
    /// The performance indicator's range covers the last this many bars.
    pub indicator_bars: u32,
    /// Show played notes as a score above the beat grid.
    pub show_score: bool,
    /// Size of that score: the distance between staff lines.
    pub score_size: f32,
    /// Size of the score in the Results (Score + Audio).
    pub results_score_size: f32,
    /// The spectral waveform on the beat grid and in the Results.
    pub wave: WavePrefs,
}

impl Default for ViewPrefs {
    fn default() -> Self {
        Self {
            grid_zoom: ZOOM_DEFAULT,
            indicator_bars: 2,
            show_score: true,
            score_size: 13.0,
            results_score_size: 8.0,
            wave: WavePrefs::default(),
        }
    }
}

impl ViewPrefs {
    pub const ID: &'static str = "view";

    /// The span divisor of the current zoom level.
    pub fn zoom_factor(&self) -> f64 {
        ZOOM_STEPS[self.grid_zoom.min(ZOOM_STEPS.len() - 1)]
    }
}

/// Range of the waveform's height on the beat grid, in points.
pub const WAVE_HEIGHT_RANGE: std::ops::RangeInclusive<f32> = 24.0..=160.0;
/// Range of the top of the waveform's scale, in dBFS.
pub const WAVE_TOP_RANGE: std::ops::RangeInclusive<f32> = -30.0..=0.0;
/// Range of the depth of the waveform's scale, in dB.
pub const WAVE_RANGE_RANGE: std::ops::RangeInclusive<f32> = 24.0..=72.0;
/// Range of each band's weight in the waveform's colour.
pub const BAND_WEIGHT_RANGE: std::ops::RangeInclusive<f32> = 0.0..=10.0;

/// Where the waveform sits on the beat grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WavePosition {
    /// Between the live score and the grid.
    AboveGrid,
    #[default]
    BelowGrid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WaveShape {
    /// Around a centre line, like a DJ deck.
    #[default]
    Mirrored,
    /// Up from the bottom, like a level meter.
    FromBaseline,
}

/// The spectral waveform. Its scale is a fixed dBFS window, so a level looks the same
/// all session (and across sessions).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WavePrefs {
    /// Show it on the beat grid.
    pub show: bool,
    pub position: WavePosition,
    /// Height on the beat grid, in points.
    pub height: f32,
    pub shape: WaveShape,
    /// The level at the top of the scale, in dBFS.
    pub top_db: f32,
    /// How far below the top the scale reaches, in dB.
    pub range_db: f32,
    /// Mark each note's attack loudness on the waveform.
    pub level_ticks: bool,
    /// How much the low, mid and high bands count towards the waveform's colour. The
    /// low band holds most of a bass's energy, so by default the others are lifted to
    /// show the tone and the attack at all.
    pub band_weights: [f32; 3],
}

impl Default for WavePrefs {
    fn default() -> Self {
        Self {
            show: true,
            position: WavePosition::BelowGrid,
            height: 56.0,
            shape: WaveShape::Mirrored,
            top_db: 0.0,
            range_db: 48.0,
            level_ticks: true,
            band_weights: [1.0, 2.0, 4.0],
        }
    }
}

impl WavePrefs {
    /// The fixed scale.
    pub fn scale(&self) -> DbScale {
        DbScale {
            top_db: self.top_db,
            range_db: self.range_db.max(1.0),
        }
    }
}

/// A fixed window of levels, from `top_db - range_db` (0) to `top_db` (1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DbScale {
    pub top_db: f32,
    pub range_db: f32,
}

impl DbScale {
    /// Where a level in dBFS sits, 0..1.
    pub fn height(&self, db: f32) -> f32 {
        ((db - self.top_db) / self.range_db + 1.0).clamp(0.0, 1.0)
    }

    /// Where an amplitude sits, 0..1.
    pub fn amp_height(&self, amp: f32) -> f32 {
        self.height(20.0 * amp.max(1e-9).log10())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_is_fixed_and_clamped() {
        let s = WavePrefs::default().scale();
        assert_eq!(s.height(0.0), 1.0);
        assert_eq!(s.height(-24.0), 0.5);
        assert_eq!(s.height(-60.0), 0.0);
        assert_eq!(s.height(6.0), 1.0);
        assert!((s.amp_height(0.5) - (1.0 - 6.0206 / 48.0)).abs() < 1e-4);
    }

    #[test]
    fn old_settings_get_the_waveform_defaults() {
        let v: ViewPrefs = toml::from_str("grid_zoom = 3").unwrap();
        assert_eq!(v.grid_zoom, 3);
        assert_eq!(v.wave, WavePrefs::default());
    }
}
