//! The piano's settings, shared by Basic chords and Notebook practice.

use bg_core::harmony::{self, ChordChart, ChordChecker, Scale, VoicingStyle};
use serde::{Deserialize, Serialize};

use super::piano::{ChordAccompaniment, SharedChords};

/// How the simulated player comps and sounds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PianoSettings {
    /// Comp pattern id (see `harmony::comp::PATTERNS`).
    pub comp: String,
    /// 0 = plain triads … 1 = rich, rootless voicings.
    pub jazziness: f32,
    /// Voicing width: 0 = one hand, 1 = two hands, 2 = two hands with octave doublings.
    pub width: f32,
    /// Register of the comp, in octaves (4 = around middle C).
    pub center_octave: i8,
    /// 0 = machine-exact … 1 = loose timing and dynamics.
    pub humanize: f32,
    pub piano_volume: f32,
    /// Scales every comp hit's velocity (0.2–1.5).
    pub velocity: f32,
    /// Plays the exercise's pitched targets as piano notes.
    pub play_targets: bool,
    /// Velocity of those target notes (0.1–1.0).
    pub target_velocity: f32,
    /// Seconds piano notes ring on after their written end (cut by the next attack).
    pub release: f32,
}

impl Default for PianoSettings {
    fn default() -> Self {
        Self {
            comp: "halves".into(),
            jazziness: 0.2,
            width: 0.0,
            center_octave: harmony::voicing::CENTER_OCTAVE,
            humanize: 0.0,
            piano_volume: 0.7,
            velocity: 1.0,
            play_targets: false,
            target_velocity: 0.8,
            release: 0.0,
        }
    }
}

impl PianoSettings {
    /// A comping player for `chart`, humanized and released as these settings ask.
    #[allow(clippy::too_many_arguments)]
    pub fn accompaniment(
        &self,
        chart: ChordChart,
        key: Scale,
        checker: &'static dyn ChordChecker,
        a4: f32,
        seed: u64,
        shared: SharedChords,
    ) -> ChordAccompaniment {
        let mut acc = ChordAccompaniment::new(
            chart,
            key,
            checker,
            self.comp.clone(),
            VoicingStyle {
                jazziness: self.jazziness,
                width: self.width,
                center_octave: self.center_octave,
            },
            self.piano_volume,
            a4,
            seed,
            shared,
        );
        acc.velocity = self.velocity.clamp(0.2, 1.5);
        acc.with_humanize(self.humanize).with_release(self.release)
    }
}
