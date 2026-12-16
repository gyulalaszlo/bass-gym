//! Pure edits of an entry. The caller snaps positions to its grid; these rules only keep
//! the entry well formed.

use crate::harmony::{ChordSpec, Scale};

use super::{ChordMark, EntryData, map_pitch_raw};

/// One change to an entry.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Delete(usize),
    Move { note: usize, to_tick: u32 },
    Length { note: usize, ticks: u32 },
    Pitch { note: usize, semitones: i8 },
    Accent(usize),
    SetChord { pos: u32, chord: Option<ChordSpec> },
    MoveChord { from: u32, to: u32 },
    Trim(Option<(u32, u32)>),
    Transpose(Scale),
    Bars(u32),
}

/// Applies `edit`, keeping the entry sorted and within its bars.
pub fn apply(data: &mut EntryData, edit: Edit) {
    match edit {
        Edit::Delete(note) => {
            if note < data.notes.len() {
                data.notes.remove(note);
            }
        }
        Edit::Move { note, to_tick } => {
            let end = data.total_ticks();
            let to = to_tick.min(end.saturating_sub(1));
            if data
                .notes
                .iter()
                .enumerate()
                .any(|(i, n)| i != note && n.pos == to)
            {
                return;
            }
            if let Some(n) = data.notes.get_mut(note) {
                n.pos = to;
            }
        }
        Edit::Length { note, ticks } => {
            if let Some(n) = data.notes.get(note) {
                let pos = n.pos;
                let limit = data
                    .notes
                    .get(note + 1)
                    .map_or(data.total_ticks(), |x| x.pos);
                let max = limit.saturating_sub(pos).max(1);
                data.notes[note].len = ticks.clamp(1, max);
            }
        }
        Edit::Pitch { note, semitones } => {
            if let Some(n) = data.notes.get_mut(note)
                && let Some(midi) = n.midi
            {
                n.midi = Some((midi as i32 + semitones as i32).clamp(0, 127) as u8);
            }
        }
        Edit::Accent(note) => {
            if let Some(n) = data.notes.get_mut(note) {
                n.accent = !n.accent;
            }
        }
        Edit::SetChord { pos, chord } => {
            let pos = pos.min(data.total_ticks().saturating_sub(1));
            match chord {
                Some(chord) => {
                    if let Some(mark) = data.chords.iter_mut().find(|m| m.pos == pos) {
                        mark.chord = chord;
                    } else {
                        data.chords.push(ChordMark { pos, chord });
                    }
                }
                None => data.chords.retain(|m| m.pos != pos),
            }
        }
        Edit::MoveChord { from, to } => {
            let end = data.total_ticks();
            let to = to.min(end.saturating_sub(1));
            if to != from && data.chords.iter().any(|m| m.pos == to) {
                return;
            }
            if let Some(mark) = data.chords.iter_mut().find(|m| m.pos == from) {
                mark.pos = to;
            }
        }
        Edit::Trim(trim) => {
            let end = data.total_ticks();
            data.trim = match trim {
                Some((a, b)) => {
                    let (a, b) = (a.min(end), b.min(end));
                    (a < b).then_some((a, b))
                }
                None => None,
            };
        }
        Edit::Transpose(key) => {
            let from = data.key;
            let low = data
                .notes
                .iter()
                .filter_map(|n| n.midi)
                .map(|m| map_pitch_raw(m, from, key))
                .min()
                .unwrap_or(40);
            let shift = if low < 28 {
                12 * ((28 - low + 11) / 12)
            } else {
                0
            };
            for note in &mut data.notes {
                if let Some(midi) = note.midi {
                    note.midi = Some((map_pitch_raw(midi, from, key) + shift).clamp(0, 127) as u8);
                }
            }
            data.key = key;
        }
        Edit::Bars(bars) => {
            data.bars = bars.max(1);
        }
    }
    normalise(data);
}

/// Sorts notes and chords, clamps lengths to the next note, and trims the entry.
fn normalise(data: &mut EntryData) {
    let end = data.total_ticks();
    data.notes.retain(|n| n.pos < end);
    data.notes.sort_by_key(|n| n.pos);
    for i in 0..data.notes.len() {
        let pos = data.notes[i].pos;
        let limit = data.notes.get(i + 1).map_or(end, |n| n.pos);
        let max = limit.saturating_sub(pos).max(1);
        data.notes[i].len = data.notes[i].len.clamp(1, max);
    }
    data.chords.retain(|c| c.pos < end);
    data.chords.sort_by_key(|c| c.pos);
    let mut last = None;
    data.chords.retain(|c| {
        let keep = last != Some(c.pos);
        last = Some(c.pos);
        keep
    });
    if let Some((a, b)) = data.trim {
        let (a, b) = (a.min(end), b.min(end));
        data.trim = (a < b).then_some((a, b));
    }
}
