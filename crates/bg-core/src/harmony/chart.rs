//! A chord chart: chords with changes at any beat, looping.

use super::Chord;

/// A looping sequence of chords. `changes` says where each chord starts, in beats from
/// the chart's start; `len` is the chart's length in beats, after which it repeats.
/// Changes can fall anywhere in a bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChordChart {
    pub chords: Vec<Chord>,
    /// (start beat from the chart start, index into `chords`), sorted, the first at 0.
    pub changes: Vec<(f32, usize)>,
    /// Length in beats. The chart loops.
    pub len: f32,
}

impl ChordChart {
    /// A chart with one chord every `bars_per_chord` bars: the old uniform progression.
    pub fn uniform(progression: Vec<Chord>, beats_per_bar: f32, bars_per_chord: f32) -> Self {
        let chord_beats = (bars_per_chord * beats_per_bar).max(1.0);
        let changes = (0..progression.len())
            .map(|i| (i as f32 * chord_beats, i))
            .collect();
        let len = progression.len() as f32 * chord_beats;
        Self {
            chords: progression,
            changes,
            len,
        }
    }

    /// Whether the chart has any chords to play.
    pub fn is_empty(&self) -> bool {
        self.chords.is_empty() || self.changes.is_empty() || self.len <= 0.0
    }

    /// The chord at a chart-slot counter counted from the start, not wrapped.
    pub fn chord_at(&self, pos: usize) -> &Chord {
        &self.chords[self.chord_index(pos)]
    }

    /// The index into `chords` for a chart-slot counter counted from the start.
    pub fn chord_index(&self, pos: usize) -> usize {
        let n = self.changes.len();
        self.changes[pos % n].1
    }

    /// The chords touching bar `index` of `beats` beats: (start beat in the bar, end beat
    /// in the bar, chart-slot counter counted from the start, not wrapped).
    pub fn segments(&self, bar_index: i64, beats: f32) -> Vec<(f32, f32, usize)> {
        let beats = beats.max(1.0);
        if self.is_empty() {
            return Vec::new();
        }
        let bar_beat0 = bar_index.max(0) as f32 * beats;
        let mut out = Vec::new();
        let mut b = 0.0f32;
        while b < beats - 1e-3 {
            let abs = bar_beat0 + b;
            let loop_index = (abs / self.len).floor().max(0.0) as usize;
            let in_loop = abs - loop_index as f32 * self.len;
            let i = self
                .changes
                .partition_point(|&(start, _)| start <= in_loop + 1e-3)
                .saturating_sub(1);
            let next_change = self.changes.get(i + 1).map_or(self.len, |&(s, _)| s);
            let next_abs = loop_index as f32 * self.len + next_change;
            let next = (next_abs - bar_beat0).min(beats).max(b + 1e-4);
            let slot = loop_index * self.changes.len() + i;
            out.push((b, next, slot));
            b = next;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harmony::{ChordSpec, Mode, Scale};

    const C: Scale = Scale {
        root: 0,
        mode: Mode::Ionian,
    };

    fn progression(degrees: &[usize]) -> Vec<Chord> {
        degrees
            .iter()
            .map(|&degree| {
                C.realize(ChordSpec {
                    degree,
                    size: 4,
                    ..Default::default()
                })
            })
            .collect()
    }

    /// The old free `segments`, as the reference for the uniform charts.
    fn reference(index: i64, beats: f32, bars_per_chord: f32) -> Vec<(f32, f32, usize)> {
        let chord_beats = (bars_per_chord * beats).max(1.0);
        let bar_beat0 = index.max(0) as f32 * beats;
        let mut out = Vec::new();
        let mut b = 0.0;
        while b < beats - 1e-3 {
            let pos = ((bar_beat0 + b + 1e-3) / chord_beats).floor() as usize;
            let next_change = ((pos + 1) as f32 * chord_beats - bar_beat0).min(beats);
            out.push((b, next_change, pos));
            b = next_change;
        }
        out
    }

    #[test]
    fn uniform_matches_the_old_segments() {
        for bars_per_chord in [0.5, 1.0, 2.0, 4.0] {
            let chart = ChordChart::uniform(progression(&[0, 4, 5, 3]), 4.0, bars_per_chord);
            for index in 0..10 {
                assert_eq!(
                    chart.segments(index, 4.0),
                    reference(index, 4.0, bars_per_chord),
                    "{bars_per_chord} bars per chord, bar {index}"
                );
            }
        }
    }

    #[test]
    fn a_change_anywhere_in_a_bar_splits_it() {
        let chart = ChordChart {
            chords: progression(&[0, 4]),
            changes: vec![(0.0, 0), (2.5, 1)],
            len: 4.0,
        };
        assert_eq!(chart.segments(0, 4.0), [(0.0, 2.5, 0), (2.5, 4.0, 1)]);
    }

    #[test]
    fn charts_loop_at_their_length() {
        let chart = ChordChart {
            chords: progression(&[0, 3, 4]),
            changes: vec![(0.0, 0), (4.0, 1), (8.0, 2)],
            len: 12.0,
        };
        // Bar 3 starts the second pass.
        assert_eq!(chart.segments(3, 4.0), [(0.0, 4.0, 3)]);
        assert_eq!(chart.chord_at(3).root(), chart.chord_at(0).root());
        assert_eq!(chart.chord_at(4).root(), chart.chord_at(1).root());
    }

    #[test]
    fn a_chord_held_over_a_bar_line_keeps_its_pos() {
        // One chord over two bars: each bar is one segment, with the same slot.
        let chart = ChordChart {
            chords: progression(&[0]),
            changes: vec![(0.0, 0)],
            len: 8.0,
        };
        assert_eq!(chart.segments(0, 4.0), [(0.0, 4.0, 0)]);
        assert_eq!(chart.segments(1, 4.0), [(0.0, 4.0, 0)]);
    }
}
