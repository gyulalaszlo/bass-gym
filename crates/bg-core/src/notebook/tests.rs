use super::*;
use crate::harmony::Mode;
use crate::score::{NoteValue, ScoreEvent, ScoreKind, ScoreNote};
use crate::scoring::{Expected, ScoringThresholds};

const C: Scale = Scale {
    root: 0,
    mode: Mode::Ionian,
};

fn note_event(time: f64, played: usize, tied: bool, continuation: bool) -> ScoreEvent {
    ScoreEvent {
        time,
        beat: 0,
        value: NoteValue {
            denominator: 4,
            dots: 0,
        },
        tuplet: None,
        kind: ScoreKind::Note(ScoreNote {
            played,
            pitch: None,
            clash: false,
            chord_marks: Vec::new(),
            tied,
            continuation,
            stem_up: false,
            beam_group: None,
        }),
    }
}

fn rest_event(time: f64) -> ScoreEvent {
    ScoreEvent {
        time,
        beat: 0,
        value: NoteValue {
            denominator: 4,
            dots: 0,
        },
        tuplet: None,
        kind: ScoreKind::Rest,
    }
}

fn expected(time: f64, accent: bool) -> Expected {
    Expected {
        bar: 0,
        bpm: 120.0,
        time,
        len: 0.5,
        accent,
        window: 0.15,
    }
}

fn played(time: f64, freq: Option<f32>, matched: usize) -> Played {
    Played {
        onset: time,
        offset: Some(time + 0.4),
        peak_db: -12.0,
        level_db: None,
        freq,
        harmony: None,
        matched: Some(matched),
    }
}

fn captured_score() -> (Vec<ScoreBar>, Matcher, Vec<ScoreChord>) {
    let bar0 = ScoreBar {
        index: 0,
        start: 0.0,
        end: 2.0,
        bpm: 120.0,
        show_bpm: true,
        sig: TimeSignature::default(),
        events: vec![
            note_event(0.0, 0, false, false),
            rest_event(0.5),
            note_event(1.0, 1, false, false),
            note_event(1.5, 2, true, false),
        ],
    };
    let bar1 = ScoreBar {
        index: 1,
        start: 2.0,
        end: 4.0,
        bpm: 120.0,
        show_bpm: false,
        sig: TimeSignature::default(),
        events: vec![note_event(2.0, 3, false, true), rest_event(2.5)],
    };
    let mut m = Matcher::new(ScoringThresholds::default());
    m.expected = vec![
        expected(0.0, true),
        expected(1.0, false),
        expected(1.5, false),
        expected(2.0, false),
    ];
    m.played = vec![
        played(0.0, Some(midi_to_freq(40.0, 440.0)), 0),
        played(1.0, None, 1),
        played(1.5, Some(midi_to_freq(45.0, 440.0)), 2),
        played(2.0, Some(midi_to_freq(45.0, 440.0)), 3),
    ];
    let chords = vec![
        ScoreChord {
            start: 0.0,
            end: 1.0,
            tones: vec![0, 4, 7],
            label: "C".into(),
        },
        ScoreChord {
            start: 1.0,
            end: 2.0,
            tones: vec![7, 11, 2, 5],
            label: "G7".into(),
        },
    ];
    (vec![bar0, bar1], m, chords)
}

#[test]
fn capture_keeps_ties_ghosts_and_mid_bar_chords() {
    let (score, m, chords) = captured_score();
    let data = EntryData::capture(&score, &m, &chords, Some(C), 440.0, 1, 2);
    assert_eq!(data.bars, 2);
    assert_eq!(data.tempo, 120.0);
    assert_eq!(data.sig, TimeSignature::default());
    assert_eq!(data.key, C);
    assert_eq!(data.notes.len(), 3, "the tie across the bar line merged");
    assert_eq!(
        data.notes[0],
        EntryNote {
            pos: 0,
            len: 960,
            midi: Some(40),
            accent: true,
        }
    );
    assert_eq!(data.notes[1].midi, None, "the ghost note stays a ghost");
    assert_eq!(data.notes[1].pos, 1920);
    assert_eq!(
        data.notes[2],
        EntryNote {
            pos: 2880,
            len: 1920,
            midi: Some(45),
            accent: false,
        }
    );
    assert_eq!(data.chords.len(), 2);
    assert_eq!(data.chords[0].pos, 0);
    assert_eq!(data.chords[1].pos, 1920);
    assert_eq!(C.realize(data.chords[1].chord).root(), 7);
}

#[test]
fn render_writes_the_notes_where_they_are() {
    let data = EntryData {
        bars: 1,
        tempo: 120.0,
        notes: [0, 960, 1920, 2880]
            .into_iter()
            .zip([40, 43, 45, 47])
            .map(|(pos, midi)| EntryNote {
                pos,
                len: 900,
                midi: Some(midi),
                accent: false,
            })
            .collect(),
        ..Default::default()
    };
    let rendered = data.render(C, 120.0, 0.0);
    assert_eq!(rendered.bars.len(), 1);
    assert_eq!(rendered.matcher.expected.len(), 4);
    let times: Vec<f64> = rendered.matcher.expected.iter().map(|e| e.time).collect();
    assert_eq!(times, [0.0, 0.5, 1.0, 1.5]);
    let chords = EntryData::score_chords(&rendered);
    let score = crate::score::build(&crate::score::ScoreInput {
        bars: &rendered.bars,
        matcher: &rendered.matcher,
        chords: &chords,
        scale: Some(C),
        a4: 440.0,
        until: f64::INFINITY,
    });
    let positions: Vec<f64> = score
        .iter()
        .flat_map(|b| &b.events)
        .filter(|e| matches!(e.kind, ScoreKind::Note(_)))
        .map(|e| e.time)
        .collect();
    assert_eq!(positions, [0.0, 0.5, 1.0, 1.5]);
}

#[test]
fn render_all_ignores_the_trim() {
    let tpb = TimeSignature::default().ticks_per_bar();
    let data = EntryData {
        bars: 5,
        tempo: 120.0,
        notes: (0..5)
            .map(|i| EntryNote {
                pos: i * tpb,
                len: 480,
                midi: Some(36 + i as u8),
                accent: false,
            })
            .collect(),
        trim: Some((tpb, 2 * tpb)),
        ..Default::default()
    };
    let all = data.render_all(C, 120.0, 0.0);
    assert_eq!(all.bars.len(), 5);
    assert_eq!(all.matcher.expected.len(), 5);
    let trimmed = data.render(C, 120.0, 0.0);
    assert_eq!(trimmed.bars.len(), 1);
    assert_eq!(trimmed.matcher.expected.len(), 1);
}

#[test]
fn pitches_move_between_keys_by_degree() {
    let d_major = Scale {
        root: 2,
        mode: Mode::Ionian,
    };
    let c_dorian = Scale {
        root: 0,
        mode: Mode::Dorian,
    };
    let a_minor = Scale {
        root: 9,
        mode: Mode::Aeolian,
    };
    // Same mode: a plain transposition by the smallest root shift.
    assert_eq!(map_pitch(60, C, d_major), 62);
    // Another mode on the same root: the same degree, re-spelled.
    assert_eq!(map_pitch(64, C, c_dorian), 63); // E → Eb
    // Another root and mode: the same degree of the new scale.
    assert_eq!(map_pitch(60, C, a_minor), 57); // C → A
    // Nothing maps below open E.
    assert_eq!(map_pitch(28, C, a_minor), 36);
    for midi in 28..60 {
        assert!(map_pitch(midi, C, a_minor) >= 28, "{midi}");
    }
    // The transposition edit lifts the whole riff together.
    let mut data = EntryData {
        key: C,
        notes: [40, 41, 43, 45]
            .into_iter()
            .map(|m| EntryNote {
                pos: 0,
                len: 100,
                midi: Some(m),
                accent: false,
            })
            .collect(),
        ..Default::default()
    };
    apply(&mut data, Edit::Transpose(d_major));
    let midis: Vec<Option<u8>> = data.notes.iter().map(|n| n.midi).collect();
    assert_eq!(midis, [Some(42), Some(43), Some(45), Some(47)]);
    assert_eq!(data.key, d_major);
}

#[test]
fn a_chart_can_change_mid_bar() {
    let mut data = EntryData {
        bars: 1,
        ..Default::default()
    };
    data.chords = vec![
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
    ];
    let chart = data.chart(C);
    assert_eq!(chart.len, 4.0);
    assert_eq!(chart.changes, [(0.0, 0), (2.0, 1)]);
    assert_eq!(chart.chords[1].root(), 7);
    assert_eq!(chart.segments(0, 4.0), [(0.0, 2.0, 0), (2.0, 4.0, 1)]);
}

#[test]
fn targets_skip_ghosts_and_count_in() {
    let data = EntryData {
        key: C,
        bars: 1,
        tempo: 120.0,
        notes: vec![
            EntryNote {
                pos: 0,
                len: 400,
                midi: Some(40),
                accent: false,
            },
            EntryNote {
                pos: 960,
                len: 400,
                midi: None,
                accent: false,
            },
        ],
        ..Default::default()
    };
    let rendered = data.render(C, 120.0, 0.0);
    let targets = data.targets_for_bar(&rendered.bars[0], C);
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].midi, 40);
    let mut count_in = rendered.bars[0].clone();
    count_in.index = -1;
    assert!(data.targets_for_bar(&count_in, C).is_empty());
}

#[test]
fn edits_follow_the_rules() {
    let mut data = EntryData {
        bars: 2,
        notes: vec![
            EntryNote {
                pos: 0,
                len: 600,
                midi: Some(40),
                accent: false,
            },
            EntryNote {
                pos: 960,
                len: 900,
                midi: Some(43),
                accent: false,
            },
        ],
        chords: vec![ChordMark {
            pos: 0,
            chord: ChordSpec::default(),
        }],
        ..Default::default()
    };
    // Moving onto another note's start is a no-op.
    apply(
        &mut data,
        Edit::Move {
            note: 1,
            to_tick: 0,
        },
    );
    assert_eq!(data.notes[1].pos, 960);
    // Length is clamped to the next note.
    apply(
        &mut data,
        Edit::Length {
            note: 0,
            ticks: 2000,
        },
    );
    assert_eq!(data.notes[0].len, 960);
    apply(
        &mut data,
        Edit::Length {
            note: 1,
            ticks: 100,
        },
    );
    assert_eq!(data.notes[1].len, 100);
    apply(
        &mut data,
        Edit::Pitch {
            note: 1,
            semitones: 2,
        },
    );
    assert_eq!(data.notes[1].midi, Some(45));
    apply(&mut data, Edit::Accent(1));
    assert!(data.notes[1].accent);
    // Chords: place, replace, move and remove.
    let g = ChordSpec {
        degree: 4,
        size: 4,
        ..Default::default()
    };
    apply(
        &mut data,
        Edit::SetChord {
            pos: 960,
            chord: Some(g),
        },
    );
    assert_eq!(data.chords.len(), 2);
    apply(&mut data, Edit::MoveChord { from: 0, to: 1920 });
    assert_eq!(data.chords[0].pos, 960);
    apply(
        &mut data,
        Edit::SetChord {
            pos: 1920,
            chord: None,
        },
    );
    assert_eq!(data.chords.len(), 1);
    // Trim clamps; an empty range clears it.
    apply(&mut data, Edit::Trim(Some((100, 99_999))));
    assert_eq!(data.trim, Some((100, data.total_ticks())));
    apply(&mut data, Edit::Trim(Some((500, 500))));
    assert_eq!(data.trim, None);
    // Shrinking drops what falls past the end.
    data.notes.push(EntryNote {
        pos: 5000,
        len: 100,
        midi: Some(50),
        accent: false,
    });
    apply(&mut data, Edit::Bars(1));
    assert_eq!(data.bars, 1);
    assert!(data.notes.iter().all(|n| n.pos < data.total_ticks()));
    assert!(data.notes.iter().any(|n| n.midi == Some(45)));
    apply(&mut data, Edit::Delete(0));
    assert_eq!(data.notes.len(), 1);
}
