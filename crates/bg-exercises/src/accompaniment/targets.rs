//! Pitched targets: a session's notes with pitches, the piano notes that can play them,
//! and the nearest-target scoring. Shared by Basic scales and Notebook practice.

use std::sync::{Arc, Mutex, MutexGuard};

use bg_audio::{SessionIo, Slot};
use bg_core::music::freq_to_midi;
use bg_core::plan::{BarPlan, PlannedNote, Target, pitch_score, planned};
use bg_sound::{SoundEvent, SoundKind};

use crate::timing_session::{Accompaniment, AccompanimentScoring};

/// The session's targets, written on the worker thread and read by the UI.
#[derive(Default)]
pub struct TargetShared {
    pub targets: Vec<Target>,
}

pub type SharedTargets = Arc<Mutex<TargetShared>>;

pub fn lock_targets(shared: &SharedTargets) -> MutexGuard<'_, TargetShared> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

/// What a session with pitched targets scores: the targets (as hits), not the groove,
/// which a held note can leave out; and their pitches.
pub fn scoring() -> AccompanimentScoring {
    AccompanimentScoring {
        groove: false,
        hits: true,
        ..Default::default()
    }
}

/// An accompaniment that hands out pitched targets, optionally plays them as piano
/// notes, and can drive a backing of its own (whose targets are ignored).
pub struct PitchedTargets {
    source: Box<dyn FnMut(&BarPlan) -> Vec<Target> + Send>,
    backing: Option<Box<dyn Accompaniment>>,
    /// (velocity, gain) of the target notes, played on `Slot::Instrument`.
    played_targets: Option<(f32, f32)>,
    a4: f32,
    shared: SharedTargets,
}

impl PitchedTargets {
    /// Clears `shared` for the new session.
    pub fn new(
        source: Box<dyn FnMut(&BarPlan) -> Vec<Target> + Send>,
        a4: f32,
        shared: SharedTargets,
    ) -> Self {
        lock_targets(&shared).targets.clear();
        Self {
            source,
            backing: None,
            played_targets: None,
            a4,
            shared,
        }
    }

    /// Plays `backing` too. Its own targets are ignored.
    pub fn with_backing(mut self, backing: Box<dyn Accompaniment>) -> Self {
        self.backing = Some(backing);
        self
    }

    /// Plays each target on `Slot::Instrument`, as a piano note at `velocity` and `gain`.
    pub fn with_played_targets(mut self, velocity: f32, gain: f32) -> Self {
        self.played_targets = Some((velocity, gain));
        self
    }
}

impl Accompaniment for PitchedTargets {
    fn plan_bar(&mut self, bar: &BarPlan, io: &mut SessionIo) -> Vec<PlannedNote> {
        let targets = (self.source)(bar);
        lock_targets(&self.shared).targets.extend(&targets);
        if let Some((velocity, gain)) = self.played_targets {
            for t in &targets {
                io.play(
                    t.time,
                    Slot::Instrument,
                    SoundEvent {
                        kind: SoundKind::Note {
                            midi: t.midi as f32,
                            velocity,
                            duration: (t.len * 0.95) as f32,
                            release: 0.0,
                        },
                        gain,
                    },
                );
            }
        }
        if let Some(backing) = &mut self.backing {
            backing.plan_bar(bar, io);
        }
        planned(&targets)
    }

    fn judge(&self, time: f64, freq: f32) -> Option<f32> {
        let s = lock_targets(&self.shared);
        let t = s
            .targets
            .iter()
            .min_by(|a, b| (a.time - time).abs().total_cmp(&(b.time - time).abs()))?;
        Some(pitch_score(t.midi, freq_to_midi(freq, self.a4).0))
    }

    fn stop(&mut self, now: f64) {
        lock_targets(&self.shared).targets.retain(|t| t.time <= now);
        if let Some(backing) = &mut self.backing {
            backing.stop(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bg_core::TimeSignature;

    #[test]
    fn played_targets_log_one_instrument_note_per_target() {
        let mut targets = PitchedTargets::new(
            Box::new(|_| {
                vec![
                    Target {
                        time: 1.0,
                        len: 0.5,
                        accent: false,
                        midi: 40,
                    },
                    Target {
                        time: 2.0,
                        len: 0.5,
                        accent: true,
                        midi: 43,
                    },
                ]
            }),
            440.0,
            SharedTargets::default(),
        )
        .with_played_targets(0.6, 0.7);
        let bar = BarPlan {
            index: 0,
            start: 0.0,
            duration: 2.0,
            bpm: 120.0,
            beats: 4,
            sig: TimeSignature::default(),
            steps_per_beat: 1,
            muted: false,
            clicks: Vec::new(),
            notes: Vec::new(),
        };
        let mut log = Vec::new();
        targets.plan_bar(&bar, &mut SessionIo::offline_logged(0.0, 0.0, &mut log));
        let notes: Vec<(f32, f32, f32)> = log
            .iter()
            .filter(|s| s.slot == Slot::Instrument)
            .filter_map(|s| match s.ev.kind {
                SoundKind::Note { midi, velocity, .. } => Some((midi, velocity, s.ev.gain)),
                _ => None,
            })
            .collect();
        assert_eq!(notes, [(40.0, 0.6, 0.7), (43.0, 0.6, 0.7)]);
    }
}
