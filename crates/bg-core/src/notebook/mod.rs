//! The notebook: small musical ideas kept as presets, captured from a review's bars.
//!
//! An entry is a [`PresetEnvelope`](crate::preset::PresetEnvelope) whose `exercise` is
//! [`NOTEBOOK`] and whose `data` is [`EntryData`]. Times are ticks from the entry's start
//! (`PPQ` per quarter note); seconds only appear when rendering.

mod edit;

pub use edit::{Edit, apply};

use crate::harmony::{Chord, ChordChart, ChordSpec, Scale};
use crate::music::{PPQ, TimeSignature, freq_to_midi, midi_to_freq};
use crate::plan::{BarPlan, PlannedNote, Target};
use crate::preset::{PresetSchema, PresetStore, Scan};
use crate::score::{ScoreBar, ScoreChord, ScoreKind};
use crate::scoring::{Expected, Matcher, Played, ScoringThresholds};
use serde::{Deserialize, Serialize};

/// The envelope `exercise` an entry is stored under. Never change it.
pub const NOTEBOOK: &str = "notebook";

/// The notebook's data version.
pub struct NotebookSchema;

impl PresetSchema for NotebookSchema {
    fn current_version(&self) -> u32 {
        1
    }
}

/// One entry's data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EntryData {
    pub sig: TimeSignature,
    /// The tempo it was played at (bpm of `sig`'s beat).
    pub tempo: f32,
    pub key: Scale,
    /// Length in whole bars.
    pub bars: u32,
    /// Sorted by position, one voice.
    pub notes: Vec<EntryNote>,
    /// Sorted by position; each lasts until the next (or the end).
    pub chords: Vec<ChordMark>,
    /// Non-destructive: ticks `[from, to)`; `None` is the whole entry.
    pub trim: Option<(u32, u32)>,
    /// Index into the notebook theme's colour swatches.
    pub colour: Option<u8>,
    /// Free-form notes (the envelope's description is the short one).
    pub notes_text: String,
    pub audio: Option<EntryAudio>,
    /// The exercise id it came from (`""` when typed in).
    pub source: String,
}

impl Default for EntryData {
    fn default() -> Self {
        Self {
            sig: TimeSignature::default(),
            tempo: 100.0,
            key: Scale::default(),
            bars: 1,
            notes: Vec::new(),
            chords: Vec::new(),
            trim: None,
            colour: None,
            notes_text: String::new(),
            audio: None,
            source: String::new(),
        }
    }
}

/// A note, in ticks from the entry's start. `midi` `None` is a ghost note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryNote {
    pub pos: u32,
    pub len: u32,
    pub midi: Option<u8>,
    pub accent: bool,
}

/// A key-relative chord change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChordMark {
    pub pos: u32,
    pub chord: ChordSpec,
}

/// The captured audio clip next to the entry's JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EntryAudio {
    /// `<uuid>.wav` next to the JSON.
    pub file: String,
    /// Seconds into the WAV where tick 0 falls.
    pub offset: f64,
}

/// A score of an entry, ready for the editor, a preview or playback.
#[derive(Clone, Debug)]
pub struct Rendered {
    pub bars: Vec<BarPlan>,
    pub matcher: Matcher,
    /// (start, end, chord), absolute transport time.
    pub chords: Vec<(f64, f64, Chord)>,
}

impl EntryData {
    pub fn ticks_per_bar(&self) -> u32 {
        self.sig.ticks_per_bar()
    }

    pub fn total_ticks(&self) -> u32 {
        self.ticks_per_bar() * self.bars.max(1)
    }

    /// The trimmed region, or the whole entry, in ticks.
    pub fn region(&self) -> (u32, u32) {
        let end = self.total_ticks();
        match self.trim {
            Some((a, b)) if a < b => (a.min(end), b.min(end)),
            _ => (0, end),
        }
    }

    /// The first whole bar of the region.
    pub fn loop_start_bar(&self) -> u32 {
        self.region().0 / self.ticks_per_bar().max(1)
    }

    pub fn loop_start_tick(&self) -> u32 {
        self.loop_start_bar() * self.ticks_per_bar()
    }

    /// The trimmed region rounded out to whole bars.
    pub fn loop_bars(&self) -> u32 {
        let tpb = self.ticks_per_bar().max(1);
        let (from, to) = self.region();
        let first = from / tpb;
        let last = (to + tpb - 1) / tpb;
        (last - first).max(1).min(self.bars.max(1))
    }

    pub fn preview_bars(&self) -> u32 {
        self.loop_bars().min(2)
    }

    /// Captures the selected bars of an already-built score.
    #[allow(clippy::too_many_arguments)]
    pub fn capture(
        score: &[ScoreBar],
        m: &Matcher,
        chords: &[ScoreChord],
        key: Option<Scale>,
        a4: f32,
        from_bar: i64,
        to_bar: i64,
    ) -> EntryData {
        let key = key.unwrap_or_default();
        let selected: Vec<&ScoreBar> = score
            .iter()
            .filter(|b| (from_bar..=to_bar).contains(&(b.index + 1)))
            .collect();
        let Some(first) = selected.first() else {
            return EntryData {
                key,
                ..Default::default()
            };
        };
        let sig = first.sig;
        let tpb = sig.ticks_per_bar();
        let beat_len = (first.end - first.start) / first.sig.num.max(1) as f64;
        let mut data = EntryData {
            sig,
            tempo: first.bpm,
            key,
            bars: selected.len() as u32,
            ..Default::default()
        };
        let mut notes: Vec<EntryNote> = Vec::new();
        for (offset, bar) in selected.iter().enumerate() {
            let bar_beat = (bar.end - bar.start) / bar.sig.num.max(1) as f64;
            let bar_ticks = offset as u32 * tpb;
            let tick = |time: f64| {
                bar_ticks as i64
                    + ((time - bar.start) / bar_beat * sig.ticks_per_beat() as f64).round() as i64
            };
            for (i, event) in bar.events.iter().enumerate() {
                let ScoreKind::Note(n) = &event.kind else {
                    continue;
                };
                let pos = tick(event.time).clamp(0, data.total_ticks() as i64) as u32;
                let next = bar
                    .events
                    .get(i + 1)
                    .map_or(bar.end, |e| e.time)
                    .max(event.time);
                let end = tick(next).min((bar_ticks + tpb) as i64) as u32;
                if n.continuation {
                    if let Some(last) = notes.last_mut() {
                        last.len = last.len.max(end.saturating_sub(last.pos));
                    }
                    continue;
                }
                let played = &m.played[n.played];
                let midi = played
                    .freq
                    .map(|f| freq_to_midi(f, a4).0.clamp(0, 127) as u8);
                let accent = played
                    .matched
                    .and_then(|i| m.expected.get(i))
                    .is_some_and(|e| e.accent);
                notes.push(EntryNote {
                    pos,
                    len: end.saturating_sub(pos).max(1),
                    midi,
                    accent,
                });
            }
        }
        notes.sort_by_key(|n| n.pos);
        data.notes = notes;

        let region_start = first.start;
        let region_end = selected.last().map_or(first.end, |b| b.end);
        let mut marks: Vec<ChordMark> = Vec::new();
        for c in chords {
            if c.end <= region_start || c.start >= region_end || c.tones.is_empty() {
                continue;
            }
            let at = c.start.max(region_start);
            let pos = (((at - region_start) / beat_len) * sig.ticks_per_beat() as f64)
                .round()
                .clamp(0.0, data.total_ticks() as f64) as u32;
            let mark = ChordMark {
                pos,
                chord: ChordSpec::from_tones(&c.tones, key),
            };
            if marks.last().is_none_or(|m| m.chord != mark.chord) {
                marks.push(mark);
            }
        }
        marks.sort_by_key(|m| m.pos);
        data.chords = marks;
        data
    }

    /// Renders the trimmed region (rounded out to whole bars) at `tempo`, from `start`,
    /// with the notes mapped from this entry's key into `key`.
    pub fn render(&self, key: Scale, tempo: f32, start: f64) -> Rendered {
        self.render_bars(self.loop_start_bar(), self.loop_bars(), key, tempo, start)
    }

    /// Renders every bar of the entry, ignoring the trim. The editor uses this so the
    /// whole entry stays visible while the trim is adjusted.
    pub fn render_all(&self, key: Scale, tempo: f32, start: f64) -> Rendered {
        self.render_bars(0, self.bars.max(1), key, tempo, start)
    }

    /// The shared body of [`render`](Self::render) and [`render_all`](Self::render_all):
    /// `bars` bars from entry bar `first_bar`, in the same tempo and key.
    fn render_bars(
        &self,
        first_bar: u32,
        bars: u32,
        key: Scale,
        tempo: f32,
        start: f64,
    ) -> Rendered {
        let sig = self.sig;
        let tpb = sig.ticks_per_bar().max(1);
        let sec_per_tick = sig.seconds_per_tick(tempo.max(1.0));
        let tick_start = first_bar * tpb;
        let tick_end = tick_start + bars * tpb;
        let bar_duration = sec_per_tick * tpb as f64;
        let mut plans: Vec<BarPlan> = (0..bars)
            .map(|i| BarPlan {
                index: i as i64,
                start: start + i as f64 * bar_duration,
                duration: bar_duration,
                bpm: tempo,
                beats: sig.num.max(1),
                sig,
                steps_per_beat: 4,
                muted: false,
                clicks: Vec::new(),
                notes: Vec::new(),
            })
            .collect();
        let mut matcher = Matcher::new(ScoringThresholds::default());
        let mut played: Vec<Played> = Vec::new();
        let notes: Vec<EntryNote> = self
            .notes
            .iter()
            .filter(|n| n.pos >= tick_start && n.pos < tick_end)
            .copied()
            .collect();
        for bar in &mut plans {
            let bar_tick = tick_start + bar.index as u32 * tpb;
            let mut hits: Vec<(f64, f64, bool, u8)> = Vec::new();
            for note in &notes {
                if note.pos < bar_tick || note.pos >= bar_tick + tpb {
                    continue;
                }
                let Some(midi) = note.midi.map(|m| self.mapped_midi(m, key)) else {
                    continue;
                };
                let time = bar.start + (note.pos - bar_tick) as f64 * sec_per_tick;
                let len = (note.len as f64 * sec_per_tick)
                    .min(bar.end() - time)
                    .max(0.01);
                hits.push((time, len, note.accent, midi));
            }
            bar.notes = hits
                .iter()
                .map(|&(time, len, accent, _)| PlannedNote { time, len, accent })
                .collect();
            let base = matcher.expected.len();
            matcher.add_bar(bar);
            for (k, &(time, len, _, midi)) in hits.iter().enumerate() {
                played.push(Played {
                    onset: time,
                    offset: Some(time + len),
                    peak_db: 0.0,
                    level_db: None,
                    freq: Some(midi_to_freq(midi as f32, 440.0)),
                    harmony: None,
                    matched: Some(base + k),
                });
            }
        }
        matcher.played = played;

        let mut chords = Vec::new();
        let entry_end = self.total_ticks();
        for (i, mark) in self.chords.iter().enumerate() {
            let span_end = self.chords.get(i + 1).map_or(entry_end, |m| m.pos);
            let from = mark.pos.max(tick_start);
            let to = span_end.min(tick_end);
            if to > from {
                chords.push((
                    start + (from - tick_start) as f64 * sec_per_tick,
                    start + (to - tick_start) as f64 * sec_per_tick,
                    key.realize(mark.chord),
                ));
            }
        }
        Rendered {
            bars: plans,
            matcher,
            chords,
        }
    }

    /// The chords of a rendered entry, in the score's neutral form.
    pub fn score_chords(rendered: &Rendered) -> Vec<ScoreChord> {
        rendered
            .chords
            .iter()
            .map(|(start, end, chord)| ScoreChord {
                start: *start,
                end: *end,
                tones: chord.tones(),
                label: chord.name(),
            })
            .collect()
    }

    /// The chord chart of the trimmed loop, in `key`.
    pub fn chart(&self, key: Scale) -> ChordChart {
        if self.chords.is_empty() {
            return ChordChart::default();
        }
        let tpb = self.ticks_per_bar().max(1);
        let loop_start = self.loop_start_tick();
        let loop_end = loop_start + self.loop_bars() * tpb;
        let entry_end = self.total_ticks();
        let mut chords = Vec::new();
        let mut changes = Vec::new();
        for (i, mark) in self.chords.iter().enumerate() {
            let span_end = self.chords.get(i + 1).map_or(entry_end, |m| m.pos);
            let from = mark.pos.max(loop_start);
            let to = span_end.min(loop_end);
            if to <= from {
                continue;
            }
            let chord = key.realize(mark.chord);
            if changes.is_empty() {
                if from > loop_start {
                    chords.push(chord.clone());
                    changes.push((0.0, 0));
                }
                if chords.last() == Some(&chord) {
                    continue;
                }
                changes.push((
                    (from - loop_start) as f32 / self.sig.ticks_per_beat() as f32,
                    chords.len(),
                ));
                chords.push(chord);
            } else if chords.last() != Some(&chord) {
                changes.push((
                    (from - loop_start) as f32 / self.sig.ticks_per_beat() as f32,
                    chords.len(),
                ));
                chords.push(chord);
            }
        }
        if chords.is_empty() {
            return ChordChart::default();
        }
        ChordChart {
            chords,
            changes,
            len: (self.loop_bars() * self.sig.num.max(1)) as f32,
        }
    }

    /// The notes of loop bar `bar.index.rem_euclid(loop_bars)` within the trim, in seconds
    /// on `bar`. Ghost notes aren't targets.
    pub fn targets_for_bar(&self, bar: &BarPlan, key: Scale) -> Vec<Target> {
        if bar.is_count_in() || self.notes.is_empty() {
            return Vec::new();
        }
        let tpb = self.ticks_per_bar().max(1);
        let bars = self.loop_bars().max(1) as i64;
        let index = bar.index.rem_euclid(bars) as u32;
        let bar_tick = self.loop_start_tick() + index * tpb;
        let (from, to) = self.region();
        let sec_per_tick = bar.duration / tpb as f64;
        let mut out = Vec::new();
        for note in &self.notes {
            if note.pos < bar_tick
                || note.pos >= bar_tick + tpb
                || note.pos < from
                || note.pos >= to
            {
                continue;
            }
            let Some(midi) = note.midi.map(|m| self.mapped_midi(m, key)) else {
                continue;
            };
            let time = bar.start + (note.pos - bar_tick) as f64 * sec_per_tick;
            let len = (note.len as f64 * sec_per_tick).min(bar.end() - time);
            out.push(Target {
                time,
                len,
                accent: note.accent,
                midi,
            });
        }
        out
    }

    /// The mapped pitch with the octave rule applied to the whole entry.
    fn mapped_midi(&self, midi: u8, key: Scale) -> u8 {
        let raw = map_pitch_raw(midi, self.key, key);
        let shift = 12 * self.octave_lift(key);
        (raw + shift).clamp(0, 127) as u8
    }

    fn octave_lift(&self, key: Scale) -> i32 {
        let low = self
            .notes
            .iter()
            .filter_map(|n| n.midi)
            .map(|m| map_pitch_raw(m, self.key, key))
            .min()
            .unwrap_or(40);
        if low < 28 { (28 - low + 11) / 12 } else { 0 }
    }
}

/// Maps a pitch from one scale to another: the same scale degree plus chromatic offset,
/// in `to`. A mode change re-spells the degrees; the same mode transposes by the
/// smallest root shift. The result is kept at or above open E (28).
pub fn map_pitch(midi: u8, from: Scale, to: Scale) -> u8 {
    let raw = map_pitch_raw(midi, from, to);
    let raw = if raw < 28 {
        raw + 12 * ((28 - raw + 11) / 12)
    } else {
        raw
    };
    raw.clamp(0, 127) as u8
}

/// [`map_pitch`] without the octave lift, so a whole riff can be lifted together.
fn map_pitch_raw(midi: u8, from: Scale, to: Scale) -> i32 {
    let m = midi as i32;
    if from == to {
        return m;
    }
    if from.mode == to.mode {
        let mut shift = (to.root as i32 - from.root as i32).rem_euclid(12);
        if shift > 6 {
            shift -= 12;
        }
        return m + shift;
    }
    let fpcs = from.pitch_classes();
    let mut below = m;
    while below > 0 && !fpcs.contains(&(below.rem_euclid(12) as u8)) {
        below -= 1;
    }
    let offset = m - below;
    let degree = fpcs
        .iter()
        .position(|&pc| pc == (below.rem_euclid(12) as u8))
        .unwrap_or(0);
    let target = to.pitch_classes()[degree] as i32;
    let mut base = m - m.rem_euclid(12) + target;
    while base > m + 6 {
        base -= 12;
    }
    while base < m - 6 {
        base += 12;
    }
    base + offset
}

/// The notebook's preset store: one root, the notebook dir itself.
pub fn store(notebook_dir: &std::path::Path) -> PresetStore {
    PresetStore::new(vec![notebook_dir.to_path_buf()])
}

/// Scans the notebook for entries and folders.
pub fn scan(store: &PresetStore) -> Scan {
    store.scan(NOTEBOOK, &NotebookSchema)
}

/// A fresh envelope for an entry.
pub fn envelope(name: &str, data: &EntryData) -> crate::preset::PresetEnvelope {
    crate::preset::PresetEnvelope::new(
        NOTEBOOK,
        NotebookSchema.current_version(),
        name,
        serde_json::to_value(data).unwrap_or_default(),
    )
}

/// Ticks per quarter note, for callers building ticks.
pub const TICKS_PER_QUARTER: u32 = PPQ;

/// The last expected note's end, if any (for tests and the editor).
pub fn expected_end(m: &Matcher) -> f64 {
    m.expected
        .iter()
        .map(|e: &Expected| e.time + e.len)
        .fold(0.0, f64::max)
}

#[cfg(test)]
mod tests;
