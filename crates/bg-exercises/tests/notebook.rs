//! Notebook practice end to end, without audio hardware: a one-bar entry with a mid-bar
//! chord change is practised in another key, and its transposed pitches are graded.

use std::f32::consts::TAU;

use bg_audio::{SessionIo, SessionLogic, SessionState};
use bg_core::harmony::{ChordSpec, Mode, Scale};
use bg_core::notebook::{self, ChordMark, EntryData, EntryNote};
use bg_core::session::{AutoStop, Span, StopCondition, Trigger};
use bg_core::{Grade, GradeMode, ScoringThresholds, SessionConfig};
use bg_dsp::{NoteDetector, NoteDetectorConfig, NoteEvent};
use bg_exercises::accompaniment::{PianoSettings, SharedChords, SharedTargets, lock_chords};
use bg_exercises::basic_chords::{BasicChordsData, NotebookSettings, notebook_session};
use bg_exercises::timing_session::{SharedTiming, lock};

const SR: f32 = 48_000.0;
const BAR0: f64 = 0.3;

fn pluck(out: &mut [f32], start: f64, dur: f64, midi: i32) {
    let freq = 440.0 * 2f32.powf((midi as f32 - 69.0) / 12.0);
    let s0 = (start * SR as f64) as usize;
    let len = ((dur + 0.03) * SR as f64) as usize;
    for i in 0..len.min(out.len().saturating_sub(s0)) {
        let t = i as f32 / SR;
        let release = if t as f64 > dur {
            (-(t - dur as f32) / 0.006).exp()
        } else {
            1.0
        };
        let env = (t / 0.002).min(1.0) * (-t / 1.0).exp() * release;
        let tone: f32 = (1..6)
            .map(|h| (TAU * freq * h as f32 * t).sin() / h as f32)
            .sum();
        out[s0 + i] += 0.4 * env * tone;
    }
}

fn entry() -> EntryData {
    let c = Scale {
        root: 0,
        mode: Mode::Ionian,
    };
    EntryData {
        sig: bg_core::TimeSignature::default(),
        tempo: 120.0,
        key: c,
        bars: 1,
        notes: vec![
            EntryNote {
                pos: 0,
                len: 800,
                midi: Some(36),
                accent: false,
            },
            EntryNote {
                pos: 960,
                len: 800,
                midi: Some(40),
                accent: false,
            },
        ],
        chords: vec![
            ChordMark {
                pos: 0,
                chord: ChordSpec {
                    degree: 0,
                    size: 3,
                    ..Default::default()
                },
            },
            ChordMark {
                pos: 1920,
                chord: ChordSpec {
                    degree: 4,
                    size: 4,
                    ..Default::default()
                },
            },
        ],
        ..Default::default()
    }
}

#[test]
fn the_piano_plays_the_riff_on_the_instrument_slot() {
    use bg_audio::{Recording, Slot};
    use bg_sound::SoundKind;
    let entry = entry();
    let data = BasicChordsData {
        session: SessionConfig {
            tempo: 120.0,
            count_in_bars: 0,
            key: entry.key,
            auto_stop: AutoStop {
                enabled: true,
                when: StopCondition::Trigger(Trigger::After(Span::Bars(1))),
                ..Default::default()
            },
            ..Default::default()
        },
        notebook: Some(NotebookSettings {
            entry: None,
            score_pitch: false,
        }),
        piano: PianoSettings {
            play_targets: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut session = notebook_session(
        &entry,
        &data,
        440.0,
        1,
        GradeMode::Combined,
        ScoringThresholds::default(),
        SharedTiming::default(),
        SharedChords::default(),
        SharedTargets::default(),
        false,
    );
    let sounds = bg_exercises::timing_session::offline_sounds(&mut session, 5.0);
    assert!(sounds.iter().all(|s| s.delivered));
    let played: Vec<(f32, f32)> = sounds
        .iter()
        .filter(|s| s.slot == Slot::Instrument)
        .filter_map(|s| match s.ev.kind {
            SoundKind::Note { midi, velocity, .. } => Some((midi, velocity)),
            _ => None,
        })
        .collect();
    assert_eq!(played, [(36.0, 0.8), (40.0, 0.8)]);
    let recording = Recording::from_clip(None, sounds, 5.0);
    assert_eq!(
        recording
            .sounds
            .iter()
            .filter(|s| s.slot == Slot::Instrument)
            .count(),
        2
    );
}

#[test]
fn notebook_practice_without_play_targets_logs_no_piano_target_notes() {
    use bg_audio::Slot;
    let entry = entry();
    let data = BasicChordsData {
        session: SessionConfig {
            tempo: 120.0,
            count_in_bars: 0,
            key: entry.key,
            auto_stop: AutoStop {
                enabled: true,
                when: StopCondition::Trigger(Trigger::After(Span::Bars(1))),
                ..Default::default()
            },
            ..Default::default()
        },
        notebook: Some(NotebookSettings {
            entry: None,
            score_pitch: false,
        }),
        ..Default::default()
    };
    let mut session = notebook_session(
        &entry,
        &data,
        440.0,
        1,
        GradeMode::Combined,
        ScoringThresholds::default(),
        SharedTiming::default(),
        SharedChords::default(),
        SharedTargets::default(),
        false,
    );
    let sounds = bg_exercises::timing_session::offline_sounds(&mut session, 5.0);
    assert!(
        sounds
            .iter()
            .filter(|s| s.slot == Slot::Instrument)
            .filter(|s| matches!(s.ev.kind, bg_sound::SoundKind::Note { .. }))
            .count()
            == 0
    );
}

#[test]
fn notebook_practice_uses_the_entrys_transposed_notes_and_chords() {
    let entry = entry();
    let d_major = Scale {
        root: 2,
        mode: Mode::Ionian,
    };
    let data = BasicChordsData {
        session: SessionConfig {
            tempo: 120.0,
            count_in_bars: 0,
            key: d_major,
            auto_stop: AutoStop {
                enabled: true,
                when: StopCondition::Trigger(Trigger::After(Span::Bars(1))),
                ..Default::default()
            },
            ..Default::default()
        },
        notebook: Some(NotebookSettings {
            entry: None,
            score_pitch: true,
        }),
        ..Default::default()
    };
    let timing = SharedTiming::default();
    let chords = SharedChords::default();
    let targets = SharedTargets::default();
    let mut session = notebook_session(
        &entry,
        &data,
        440.0,
        1,
        GradeMode::Combined,
        ScoringThresholds::default(),
        timing.clone(),
        chords.clone(),
        targets.clone(),
        true,
    );

    let first = notebook::map_pitch(36, entry.key, d_major);
    let second = notebook::map_pitch(40, entry.key, d_major);
    assert_eq!((first, second), (38, 42));
    // The second note is played a semitone wrong.
    let played = [first, second + 1];
    let times = [BAR0, BAR0 + 0.5];
    let mut audio = vec![0.0f32; ((BAR0 + 3.0) * SR as f64) as usize];
    for (&t, &midi) in times.iter().zip(&played) {
        pluck(&mut audio, t, 0.4, midi as i32);
    }

    session.start(&mut SessionIo::offline(0.0, 0.0));
    let mut detector = NoteDetector::new(SR, NoteDetectorConfig::default());
    let mut events = Vec::new();
    let mut onset = 0u64;
    for (i, chunk) in audio.chunks(256).enumerate() {
        events.clear();
        detector.process(chunk, &mut events);
        for ev in &events {
            match *ev {
                NoteEvent::On { sample, level_db } => {
                    onset = sample;
                    session.note_on(sample as f64 / SR as f64, level_db);
                }
                NoteEvent::Off { sample, peak_db } => {
                    let from = onset as usize + (0.008 * SR) as usize;
                    let freq = bg_dsp::detect(&audio[from..sample as usize], SR).map(|r| r.freq);
                    if let Some(f) = freq {
                        session.note_pitch(onset as f64 / SR as f64, f);
                    }
                    session.note_off(sample as f64 / SR as f64, peak_db, freq);
                }
                NoteEvent::Noise { .. } => {}
            }
        }
        let now = ((i + 1) * 256) as f64 / SR as f64;
        if session.tick(&mut SessionIo::offline(now, 0.0)) == SessionState::Finished {
            session.stop(&mut SessionIo::offline(now, 0.0));
            break;
        }
    }

    let t = lock(&timing);
    assert_eq!(t.matcher.expected.len(), 2);
    let grades: Vec<Grade> = t
        .matcher
        .outcomes
        .iter()
        .map(|o| o.grade.unwrap())
        .collect();
    assert_eq!(grades, [Grade::Good, Grade::Poor]);

    let c = lock_chords(&chords);
    assert_eq!(c.spans.len(), 2, "one span per chord half of the bar");
    assert_eq!(c.spans[0].chord.root(), 2); // D
    assert_eq!(c.spans[1].chord.root(), 9); // A
    let targets = bg_exercises::accompaniment::lock_targets(&targets);
    assert_eq!(targets.targets.len(), 2);
    assert_eq!(targets.targets[0].midi, 38);
}
