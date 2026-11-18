//! Matching detected notes against expected notes, grading, and aggregate statistics.

use serde::{Deserialize, Serialize};

use crate::plan::{BarPlan, Progress};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Grade {
    Good,
    Ok,
    Poor,
    Missed,
}

impl Grade {
    pub fn is_hit(self) -> bool {
        matches!(self, Grade::Good | Grade::Ok)
    }
}

/// How chord compatibility affects a note's grade.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GradeMode {
    /// A note's grade is the worst of its timing, length and harmony grades.
    #[default]
    Combined,
    /// The grade covers timing and length only; harmony is graded separately.
    Separate,
}

/// Grade of a chord-compatibility score (1 = chord tone, 0.5 = passing tone, 0 = clash).
pub fn harmony_grade(score: f32) -> Grade {
    if score >= 0.999 {
        Grade::Good
    } else if score >= 0.5 {
        Grade::Ok
    } else {
        Grade::Poor
    }
}

/// Index into [`SessionStats::harmony`] of a judged note.
fn harmony_bucket(score: f32) -> usize {
    match harmony_grade(score) {
        Grade::Good => 0,
        Grade::Ok => 1,
        _ => 2,
    }
}

/// Evaluation tolerances. These are user preferences, not part of exercise presets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScoringThresholds {
    pub good_ms: f32,
    pub ok_ms: f32,
    /// Notes further than this from any expected note count as extra notes.
    pub window_ms: f32,
    /// Set from `SessionConfig::score_length` for each session.
    pub score_length: bool,
    /// Allowed relative length deviation for a good / ok grade.
    pub length_good: f32,
    pub length_ok: f32,
}

impl Default for ScoringThresholds {
    fn default() -> Self {
        Self {
            good_ms: 12.0,
            ok_ms: 30.0,
            window_ms: 150.0,
            score_length: true,
            length_good: 0.3,
            length_ok: 0.6,
        }
    }
}

impl ScoringThresholds {
    pub fn timing_grade(&self, ms: f32) -> Grade {
        let a = ms.abs();
        if a <= self.good_ms {
            Grade::Good
        } else if a <= self.ok_ms {
            Grade::Ok
        } else {
            Grade::Poor
        }
    }

    pub fn length_grade(&self, ratio: f32) -> Grade {
        let d = (ratio - 1.0).abs();
        if !self.score_length || d <= self.length_good {
            Grade::Good
        } else if d <= self.length_ok {
            Grade::Ok
        } else {
            Grade::Poor
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Expected {
    pub bar: i64,
    pub bpm: f32,
    pub time: f64,
    pub len: f64,
    pub accent: bool,
    /// Half-width of the matching window for this note, in seconds.
    pub window: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Played {
    pub onset: f64,
    pub offset: Option<f64>,
    pub peak_db: f32,
    /// Attack loudness in dBFS (`bg_dsp::attack_level_db`), once ~60 ms were heard.
    pub level_db: Option<f32>,
    pub freq: Option<f32>,
    /// Chord-compatibility score, when harmony is judged and the pitch is known.
    pub harmony: Option<f32>,
    /// Index of the matched expected note, `None` for an extra note.
    pub matched: Option<usize>,
}

impl Played {
    /// The attack loudness, or the peak for a note measured before levels existed.
    pub fn loudness_db(&self) -> f32 {
        self.level_db.unwrap_or(self.peak_db)
    }

    /// The attack loudness in dB above (+) or below the session's `reference`.
    pub fn relative_db(&self, reference: f32) -> Option<f32> {
        self.level_db.map(|l| l - reference)
    }
}

/// A played note's loudness for the dynamics plot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteLevel {
    /// Onset, in seconds from the session start (like `BarStats.start`).
    pub time: f64,
    /// Relative to the median, in dB.
    pub rel_db: f32,
    pub accent: bool,
    /// `None` for an extra note or one not graded yet.
    pub grade: Option<Grade>,
}

/// String noise the detector told apart from notes: never graded, kept for review.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    pub onset: f64,
    pub offset: f64,
    pub peak_db: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outcome {
    pub played: Option<usize>,
    pub timing_ms: Option<f32>,
    pub length_ratio: Option<f32>,
    pub harmony: Option<f32>,
    pub harmony_grade: Option<Grade>,
    /// The note's grade (see [`GradeMode`]).
    pub grade: Option<Grade>,
}

/// The most recently decided expected note, for the live indicator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LastNote {
    /// Timing offset (late +); `None` when the note was missed.
    pub timing_ms: Option<f32>,
    /// Timing-only grade ([`Grade::Missed`] for a missed note).
    pub grade: Grade,
}

/// Timing of the recent notes: the last decided note and the range of offsets since a
/// given time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RecentTiming {
    pub last: Option<LastNote>,
    /// (min, max) timing offset of the played notes since the start of the window.
    pub range: Option<(f32, f32)>,
}

/// A bar of the session (count-in excluded), as planned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarInfo {
    pub index: i64,
    pub start: f64,
    pub duration: f64,
    pub bpm: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Matcher {
    pub thresholds: ScoringThresholds,
    /// The planned bars, count-in excluded.
    pub bars: Vec<BarInfo>,
    /// Whether played pitches are judged against chords.
    pub harmony_enabled: bool,
    pub grade_mode: GradeMode,
    pub expected: Vec<Expected>,
    pub outcomes: Vec<Outcome>,
    pub played: Vec<Played>,
    /// String noise, in time order (see [`Noise`]).
    pub noise: Vec<Noise>,
    /// Index of the first expected note that may still change state.
    first_open: usize,
    now: f64,
}

impl Matcher {
    pub fn new(thresholds: ScoringThresholds) -> Self {
        Self {
            thresholds,
            ..Default::default()
        }
    }

    /// A matcher that also grades harmony (see [`Matcher::on_pitch`]).
    pub fn with_harmony(thresholds: ScoringThresholds, grade_mode: GradeMode) -> Self {
        Self {
            thresholds,
            harmony_enabled: true,
            grade_mode,
            ..Default::default()
        }
    }

    fn regrade(&mut self, i: usize) {
        let th = &self.thresholds;
        let o = &mut self.outcomes[i];
        if o.played.is_none() {
            return;
        }
        let mut g = th.timing_grade(o.timing_ms.unwrap_or(0.0));
        if let Some(r) = o.length_ratio {
            g = g.max(th.length_grade(r));
        }
        if let (GradeMode::Combined, Some(h)) = (self.grade_mode, o.harmony_grade) {
            g = g.max(h);
        }
        o.grade = Some(g);
    }

    /// Records the chord-compatibility score of a played note (may be called again with
    /// a better estimate).
    pub fn on_pitch(&mut self, played: usize, harmony: Option<f32>) {
        let Some(p) = self.played.get_mut(played) else {
            return;
        };
        p.harmony = harmony;
        if let Some(i) = p.matched {
            self.outcomes[i].harmony = harmony;
            self.outcomes[i].harmony_grade = harmony.map(harmony_grade);
            self.regrade(i);
        }
    }

    pub fn add_bar(&mut self, bar: &BarPlan) {
        if !bar.is_count_in() {
            self.bars.push(BarInfo {
                index: bar.index,
                start: bar.start,
                duration: bar.duration,
                bpm: bar.bpm,
            });
        }
        let max_window = self.thresholds.window_ms as f64 / 1000.0;
        for n in &bar.notes {
            self.expected.push(Expected {
                bar: bar.index,
                bpm: bar.bpm,
                time: n.time,
                len: n.len,
                accent: n.accent,
                window: max_window,
            });
            self.outcomes.push(Outcome::default());
        }
        // Each note's window extends at most half-way to its neighbours.
        let k = self.expected.len();
        for i in k.saturating_sub(bar.notes.len() + 1)..k {
            let mut w = max_window;
            if i > 0 {
                w = w.min((self.expected[i].time - self.expected[i - 1].time) / 2.0);
            }
            if i + 1 < k {
                w = w.min((self.expected[i + 1].time - self.expected[i].time) / 2.0);
            }
            self.expected[i].window = w;
        }
    }

    /// Registers a note onset; returns its index in `played`. It takes the nearest target
    /// that's free or held by a note further from it, so string noise just before a note
    /// can't keep the note from its target: the noise then counts as an extra note.
    pub fn on_onset(&mut self, onset: f64, peak_db: f32) -> usize {
        let mut best: Option<(usize, f64)> = None;
        for i in self.first_open..self.expected.len() {
            let e = &self.expected[i];
            if e.time - e.window > onset {
                break;
            }
            let d = (onset - e.time).abs();
            let held_from = self.outcomes[i]
                .played
                .and_then(|p| self.played.get(p))
                .map(|p| (p.onset - e.time).abs());
            if held_from.is_none_or(|h| d < h) && d <= e.window && best.is_none_or(|(_, bd)| d < bd)
            {
                best = Some((i, d));
            }
        }
        let idx = self.played.len();
        self.played.push(Played {
            onset,
            offset: None,
            peak_db,
            level_db: None,
            freq: None,
            harmony: None,
            matched: best.map(|b| b.0),
        });
        if let Some((i, _)) = best {
            if let Some(held) = self.outcomes[i].played.and_then(|p| self.played.get_mut(p)) {
                held.matched = None;
            }
            let ms = ((onset - self.expected[i].time) * 1000.0) as f32;
            self.outcomes[i] = Outcome {
                played: Some(idx),
                timing_ms: Some(ms),
                ..Default::default()
            };
            self.regrade(i);
        }
        idx
    }

    /// Sets the attack loudness of the played note starting at `onset`: the nearest of
    /// the last few within 5 ms, since the level can arrive after the next onset.
    pub fn on_level(&mut self, onset: f64, level_db: f32) {
        let n = self.played.len();
        if let Some(p) = self.played[n.saturating_sub(4)..]
            .iter_mut()
            .filter(|p| (p.onset - onset).abs() < 0.005)
            .min_by(|a, b| (a.onset - onset).abs().total_cmp(&(b.onset - onset).abs()))
        {
            p.level_db = Some(level_db);
        }
    }

    /// The median attack loudness of the notes played so far: what a note's relative
    /// level ([`Played::relative_db`]) is measured from.
    pub fn level_reference(&self) -> Option<f32> {
        let mut v: Vec<f32> = self.played.iter().filter_map(|p| p.level_db).collect();
        if v.is_empty() {
            return None;
        }
        v.sort_by(f32::total_cmp);
        let n = v.len();
        Some(if n % 2 == 1 {
            v[n / 2]
        } else {
            (v[n / 2 - 1] + v[n / 2]) / 2.0
        })
    }

    /// Completes a played note with its end time, final peak level and (optional) pitch.
    pub fn on_offset(&mut self, played: usize, offset: f64, peak_db: f32, freq: Option<f32>) {
        let Some(p) = self.played.get_mut(played) else {
            return;
        };
        p.offset = Some(offset);
        p.peak_db = peak_db;
        if freq.is_some() {
            p.freq = freq;
        }
        // A note without a pitch is a ghost note (a muted pluck): short on purpose, so
        // only its timing counts.
        let ghost = p.freq.is_none();
        if let Some(i) = p.matched {
            self.outcomes[i].length_ratio =
                (!ghost).then(|| ((offset - p.onset) / self.expected[i].len) as f32);
            self.regrade(i);
        }
    }

    /// Forgets the expected notes from index `keep` on (planned but never reached). Notes
    /// played early for one of them become extra notes.
    pub fn truncate_expected(&mut self, keep: usize) {
        self.expected.truncate(keep);
        self.outcomes.truncate(keep);
        for p in &mut self.played {
            p.matched = p.matched.filter(|&i| i < keep);
        }
    }

    /// Advances time, marking expected notes whose window passed unplayed as missed.
    pub fn update(&mut self, now: f64) {
        self.now = now;
        while self.first_open < self.expected.len() {
            let e = &self.expected[self.first_open];
            if e.time + e.window >= now {
                break;
            }
            let o = &mut self.outcomes[self.first_open];
            if o.played.is_none() {
                o.grade = Some(Grade::Missed);
            }
            self.first_open += 1;
        }
    }

    /// Time of the latest input activity (end of the last note, or infinity while a
    /// note is still sounding); `None` before anything was played.
    pub fn last_activity(&self) -> Option<f64> {
        self.played
            .last()
            .map(|p| p.offset.unwrap_or(f64::INFINITY))
    }

    /// The last decided note and the range of timing offsets of notes expected at or
    /// after `since`.
    pub fn recent_timing(&self, since: f64) -> RecentTiming {
        let last = self
            .outcomes
            .iter()
            .rposition(|o| o.grade.is_some())
            .map(|i| {
                let o = &self.outcomes[i];
                LastNote {
                    timing_ms: o.timing_ms,
                    grade: o
                        .timing_ms
                        .map_or(Grade::Missed, |ms| self.thresholds.timing_grade(ms)),
                }
            });
        let first = self.expected.partition_point(|e| e.time < since);
        let range = self.outcomes[first..]
            .iter()
            .filter_map(|o| o.timing_ms)
            .fold(None, |r: Option<(f32, f32)>, ms| {
                Some(r.map_or((ms, ms), |(lo, hi)| (lo.min(ms), hi.max(ms))))
            });
        RecentTiming { last, range }
    }

    pub fn stats(&self) -> SessionStats {
        let mut s = SessionStats::default();
        // The session runs from the first bar to the last bar with a decided note.
        let last_bar = self
            .expected
            .iter()
            .zip(&self.outcomes)
            .filter(|(_, o)| o.grade.is_some())
            .map(|(e, _)| e.bar)
            .max();
        if let Some(last) = last_bar {
            let bars: Vec<&BarInfo> = self.bars.iter().filter(|b| b.index <= last).collect();
            if let (Some(first), Some(lb)) = (bars.first(), bars.last()) {
                let end = lb.start + lb.duration;
                // A session stopped mid-bar ends when it was stopped.
                let end = if self.now > lb.start {
                    end.min(self.now)
                } else {
                    end
                };
                s.bars = bars.len();
                s.duration_s = end - first.start;
                s.per_bar = bars
                    .iter()
                    .map(|b| BarStats {
                        index: b.index,
                        start: b.start - first.start,
                        duration: b.duration,
                        bpm: b.bpm,
                        notes: 0,
                        hits: 0,
                        counts: [0; 4],
                        timing_ms: None,
                    })
                    .collect();
            }
        }
        // Per bar: timing offsets' sum and count, for the mean.
        let mut timing_sums = vec![(0.0f32, 0usize); s.per_bar.len()];
        for (e, o) in self.expected.iter().zip(&self.outcomes) {
            let Some(g) = o.grade else { continue };
            s.counts[g as usize] += 1;
            if let Ok(i) = s.per_bar.binary_search_by_key(&e.bar, |b| b.index) {
                let b = &mut s.per_bar[i];
                b.notes += 1;
                b.hits += g.is_hit() as usize;
                b.counts[g as usize] += 1;
                if let Some(ms) = o.timing_ms {
                    let (lo, _, hi) = b.timing_ms.unwrap_or((ms, 0.0, ms));
                    let (sum, n) = &mut timing_sums[i];
                    *sum += ms;
                    *n += 1;
                    b.timing_ms = Some((lo.min(ms), *sum / *n as f32, hi.max(ms)));
                }
            }
            let tempo = match s.per_tempo.iter_mut().find(|t| t.bpm == e.bpm) {
                Some(t) => t,
                None => {
                    s.per_tempo.push(TempoStats {
                        bpm: e.bpm,
                        ..Default::default()
                    });
                    s.per_tempo.last_mut().unwrap()
                }
            };
            tempo.notes += 1;
            if g.is_hit() {
                tempo.hits += 1;
            }
            if let Some(ms) = o.timing_ms {
                s.timing_ms.push(ms);
                tempo.timing_ms.push(ms);
            }
            if let Some(r) = o.length_ratio {
                s.length_ratios.push(r);
            }
            if let Some(p) = o.played {
                let db = self.played[p].loudness_db();
                if e.accent {
                    s.accent_levels_db.push(db)
                } else {
                    s.levels_db.push(db)
                }
                if self.harmony_enabled {
                    s.harmony[o.harmony.map_or(3, harmony_bucket)] += 1;
                }
            }
        }
        s.extra = self.played.iter().filter(|p| p.matched.is_none()).count();
        if let (Some(reference), Some(first)) = (self.level_reference(), self.bars.first()) {
            s.level_reference_db = Some(reference);
            s.note_levels = self
                .played
                .iter()
                .filter_map(|p| {
                    let rel_db = p.relative_db(reference)?;
                    let target = p.matched.and_then(|i| self.expected.get(i));
                    Some(NoteLevel {
                        time: p.onset - first.start,
                        rel_db,
                        accent: target.is_some_and(|e| e.accent),
                        grade: p.matched.and_then(|i| self.outcomes.get(i)?.grade),
                    })
                })
                .collect();
        }
        // Extra notes count for harmony too when their pitch was judged, so playing
        // freely over the chords (without targets) still has harmony statistics.
        if self.harmony_enabled {
            for h in self
                .played
                .iter()
                .filter(|p| p.matched.is_none())
                .filter_map(|p| p.harmony)
            {
                s.harmony[harmony_bucket(h)] += 1;
            }
        }
        s
    }
}

impl Progress for Matcher {
    fn bar_rate(&self, bar: i64) -> Option<f32> {
        let mut n = 0;
        let mut hits = 0;
        for (e, o) in self
            .expected
            .iter()
            .zip(&self.outcomes)
            .filter(|(e, _)| e.bar == bar)
        {
            if e.time + e.window >= self.now {
                return None;
            }
            n += 1;
            if o.grade.is_some_and(Grade::is_hit) {
                hits += 1;
            }
        }
        (n > 0).then(|| hits as f32 / n as f32)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TempoStats {
    pub bpm: f32,
    pub notes: usize,
    pub hits: usize,
    pub timing_ms: Vec<f32>,
}

/// One bar of a session: when it was, its tempo and how it went.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BarStats {
    pub index: i64,
    /// Start, in seconds from the start of the session.
    pub start: f64,
    pub duration: f64,
    pub bpm: f32,
    /// Decided notes in the bar and how many of them were hits.
    pub notes: usize,
    pub hits: usize,
    /// Decided notes by grade, indexed by `Grade as usize`.
    pub counts: [usize; 4],
    /// Lowest, mean and highest timing offset of the bar's played notes, in ms (late +).
    pub timing_ms: Option<(f32, f32, f32)>,
}

impl BarStats {
    pub fn hit_rate(&self) -> Option<f32> {
        (self.notes > 0).then(|| self.hits as f32 / self.notes as f32)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionStats {
    /// Length of the session (count-in excluded), in bars and seconds.
    pub bars: usize,
    pub duration_s: f64,
    /// Every bar of the session, in order.
    pub per_bar: Vec<BarStats>,
    /// Indexed by `Grade as usize`.
    pub counts: [usize; 4],
    pub extra: usize,
    pub timing_ms: Vec<f32>,
    pub length_ratios: Vec<f32>,
    /// Loudness of matched notes ([`Played::loudness_db`]), plain and accented.
    pub levels_db: Vec<f32>,
    pub accent_levels_db: Vec<f32>,
    /// The median loudness ([`Matcher::level_reference`]) and every played note's
    /// loudness relative to it, extras included.
    pub level_reference_db: Option<f32>,
    pub note_levels: Vec<NoteLevel>,
    pub per_tempo: Vec<TempoStats>,
    /// Played notes by chord compatibility: [chord tone, passing, clash, pitch unknown].
    /// Extra notes count when their pitch was judged; "unknown" covers matched notes only.
    pub harmony: [usize; 4],
}

impl SessionStats {
    pub fn count(&self, g: Grade) -> usize {
        self.counts[g as usize]
    }

    pub fn total(&self) -> usize {
        self.counts.iter().sum()
    }

    /// Share of played notes (with a known pitch) that were chord tones.
    pub fn harmony_rate(&self) -> Option<f32> {
        let known = self.harmony[0] + self.harmony[1] + self.harmony[2];
        (known > 0).then(|| self.harmony[0] as f32 / known as f32)
    }

    pub fn hit_rate(&self) -> Option<f32> {
        let t = self.total();
        (t > 0).then(|| (self.count(Grade::Good) + self.count(Grade::Ok)) as f32 / t as f32)
    }
}

pub fn mean(v: &[f32]) -> Option<f32> {
    (!v.is_empty()).then(|| v.iter().sum::<f32>() / v.len() as f32)
}

pub fn std_dev(v: &[f32]) -> Option<f32> {
    let m = mean(v)?;
    (v.len() > 1)
        .then(|| (v.iter().map(|x| (x - m).powi(2)).sum::<f32>() / (v.len() - 1) as f32).sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Planner;
    use crate::session::SessionConfig;

    fn setup() -> (Matcher, Vec<BarPlan>) {
        let cfg = SessionConfig {
            tempo: 120.0,
            count_in_bars: 0,
            ..Default::default()
        };
        let mut p = Planner::new(cfg, 0.0);
        let mut m = Matcher::new(ScoringThresholds::default());
        let bars: Vec<BarPlan> = (0..2).map(|_| p.next_bar(&()).unwrap()).collect();
        bars.iter().for_each(|b| m.add_bar(b));
        (m, bars)
    }

    #[test]
    fn a_closer_note_takes_the_target_from_string_noise() {
        let (mut m, _) = setup();
        let noise = m.on_onset(0.414, -40.0); // 86 ms before the target at 0.5.
        m.on_offset(noise, 0.482, -40.0, None);
        assert_eq!(m.played[noise].matched, Some(1));
        let note = m.on_onset(0.482, -20.0); // 18 ms before it.
        m.on_offset(note, 0.95, -20.0, Some(98.0));
        assert_eq!(m.played[noise].matched, None);
        assert_eq!(m.played[note].matched, Some(1));
        assert_eq!(m.outcomes[1].played, Some(note));
        assert!((m.outcomes[1].timing_ms.unwrap() + 18.0).abs() < 0.01);
        assert_eq!(m.outcomes[1].grade, Some(Grade::Ok));
    }

    #[test]
    fn ghost_notes_are_graded_for_timing_only() {
        let (mut m, _) = setup();
        // A muted pluck: no pitch, held a tenth of its quarter-note target.
        let ghost = m.on_onset(0.502, -20.0);
        m.on_offset(ghost, 0.55, -20.0, None);
        assert_eq!(m.outcomes[1].length_ratio, None);
        assert_eq!(m.outcomes[1].grade, Some(Grade::Good));
        // The same with a pitch is a note let go far too soon.
        let note = m.on_onset(1.002, -20.0);
        m.on_offset(note, 1.05, -20.0, Some(98.0));
        assert_eq!(m.outcomes[2].grade, Some(Grade::Poor));
    }

    #[test]
    fn a_further_note_leaves_the_target_alone() {
        let (mut m, _) = setup();
        let first = m.on_onset(0.505, -20.0);
        let second = m.on_onset(0.56, -20.0);
        assert_eq!(m.played[first].matched, Some(1));
        assert_eq!(m.played[second].matched, None);
    }

    #[test]
    fn truncating_unmatches_notes_played_early() {
        let (mut m, _) = setup();
        let on_time = m.on_onset(0.0, -10.0);
        let early = m.on_onset(0.45, -10.0); // Matches the target at 0.5.
        assert_eq!(m.played[early].matched, Some(1));
        m.truncate_expected(1);
        assert_eq!(m.played[on_time].matched, Some(0));
        assert_eq!(m.played[early].matched, None);
        assert_eq!((m.expected.len(), m.outcomes.len()), (1, 1));
    }

    #[test]
    fn grading_and_misses() {
        let (mut m, _) = setup();
        // Quarter notes at 0.0, 0.5, 1.0, ...
        let a = m.on_onset(0.005, -10.0);
        m.on_offset(a, 0.49, -10.0, None);
        let b = m.on_onset(0.52, -12.0);
        m.on_offset(b, 0.80, -12.0, None); // 0.56 of expected length -> ok
        let c = m.on_onset(1.2, -12.0); // extra (window is 150ms)
        m.on_offset(c, 1.3, -12.0, None);
        m.update(1.7);
        assert_eq!(m.outcomes[0].grade, Some(Grade::Good));
        assert_eq!(m.outcomes[1].grade, Some(Grade::Ok));
        assert_eq!(m.outcomes[2].grade, Some(Grade::Missed));
        assert_eq!(m.outcomes[3].grade, Some(Grade::Missed));
        assert_eq!(m.outcomes[4].grade, None);
        let s = m.stats();
        assert_eq!(s.extra, 1);
        assert_eq!(s.count(Grade::Missed), 2);
        assert!((mean(&s.timing_ms).unwrap() - 12.5).abs() < 1e-3);
        assert_eq!(m.bar_rate(0), Some(0.5));
        assert_eq!(m.bar_rate(1), None);
        // Only bar 0 has decided notes, and the session is "now" within it.
        assert_eq!(s.bars, 1);
        assert!((s.duration_s - 1.7).abs() < 1e-9);
        assert_eq!(s.per_bar[0].notes, 4);
        assert_eq!(s.per_bar[0].hits, 2);
        assert_eq!(s.per_bar[0].counts, [1, 1, 0, 2]);
        let (lo, avg, hi) = s.per_bar[0].timing_ms.unwrap();
        assert!(lo <= avg && avg <= hi && (avg - 12.5).abs() < 1e-3);
        m.update(10.0);
        let s = m.stats();
        assert_eq!(s.bars, 2);
        assert!((s.duration_s - 4.0).abs() < 1e-9);
        assert_eq!(s.per_bar[1].start, 2.0);
        assert_eq!(s.per_bar[1].hit_rate(), Some(0.0));
        assert_eq!(m.bar_rate(0), Some(0.5));
        assert_eq!(m.bar_rate(1), Some(0.0));
    }

    #[test]
    fn harmony_grading_modes() {
        for mode in [GradeMode::Combined, GradeMode::Separate] {
            let (m, _) = setup();
            let mut m = Matcher {
                harmony_enabled: true,
                grade_mode: mode,
                ..m
            };
            let a = m.on_onset(0.002, -10.0); // on time
            m.on_pitch(a, Some(0.5)); // passing tone
            let b = m.on_onset(0.501, -10.0);
            m.on_pitch(b, Some(0.0)); // clash
            m.on_pitch(b, Some(1.0)); // better estimate: chord tone
            let c = m.on_onset(1.02, -10.0); // ok timing
            m.on_pitch(c, Some(0.0));
            let grades: Vec<_> = m.outcomes[..3].iter().map(|o| o.grade.unwrap()).collect();
            match mode {
                GradeMode::Combined => assert_eq!(grades, [Grade::Ok, Grade::Good, Grade::Poor]),
                GradeMode::Separate => assert_eq!(grades, [Grade::Good, Grade::Good, Grade::Ok]),
            }
            assert_eq!(m.outcomes[2].harmony_grade, Some(Grade::Poor));
            let s = m.stats();
            assert_eq!(s.harmony, [1, 1, 1, 0]);
            assert!((s.harmony_rate().unwrap() - 1.0 / 3.0).abs() < 1e-6);
            // A judged extra note counts as well; a pitchless one doesn't.
            let extra = m.on_onset(1.25, -10.0);
            m.on_pitch(extra, Some(1.0));
            m.on_onset(1.3, -10.0);
            assert_eq!(m.stats().harmony, [2, 1, 1, 0]);
        }
    }

    #[test]
    fn recent_timing() {
        let (mut m, _) = setup();
        assert_eq!(m.recent_timing(0.0), RecentTiming::default());
        m.on_onset(0.010, -10.0); // +10 ms
        m.on_onset(0.480, -10.0); // -20 ms
        m.on_onset(1.040, -10.0); // +40 ms
        let r = m.recent_timing(0.0);
        let (lo, hi) = r.range.unwrap();
        assert!((lo + 20.0).abs() < 1e-3 && (hi - 40.0).abs() < 1e-3);
        let last = r.last.unwrap();
        assert!((last.timing_ms.unwrap() - 40.0).abs() < 1e-3);
        assert_eq!(last.grade, Grade::Poor);
        // The window only covers notes from `since` on.
        let r = m.recent_timing(0.4);
        let (lo, hi) = r.range.unwrap();
        assert!((lo + 20.0).abs() < 1e-3 && (hi - 40.0).abs() < 1e-3);
        // A miss becomes the last note, without an offset.
        m.update(1.8);
        let last = m.recent_timing(0.0).last.unwrap();
        assert_eq!(
            last,
            LastNote {
                timing_ms: None,
                grade: Grade::Missed
            }
        );
    }

    #[test]
    fn nearest_note_wins() {
        let (mut m, _) = setup();
        m.on_onset(0.26, -10.0); // slightly closer to 0.5 than 0.0, window clamps to 0.25 => extra
        m.on_onset(0.48, -10.0);
        assert_eq!(m.played[0].matched, None);
        assert_eq!(m.played[1].matched, Some(1));
        assert_eq!(m.outcomes[1].grade, Some(Grade::Ok)); // -20ms
    }

    #[test]
    fn levels_find_their_note_even_after_the_next_onset() {
        let (mut m, _) = setup();
        let a = m.on_onset(0.0, -10.0);
        m.on_offset(a, 0.02, -10.0, None);
        let b = m.on_onset(0.5, -10.0);
        // `a` was cut short: its level arrives at `b`'s onset, with a little drift.
        m.on_level(0.0004, -20.0);
        m.on_level(0.5, -14.0);
        m.on_level(3.0, -1.0); // No note there.
        assert_eq!(m.played[a].level_db, Some(-20.0));
        assert_eq!(m.played[b].level_db, Some(-14.0));
        assert_eq!(m.level_reference(), Some(-17.0));
        assert_eq!(m.played[b].relative_db(-17.0), Some(3.0));
        assert_eq!(m.played[b].loudness_db(), -14.0);
    }

    #[test]
    fn stats_list_note_levels_against_the_median() {
        let (mut m, _) = setup();
        for (i, level) in [-20.0, -14.0, -26.0].into_iter().enumerate() {
            let t = i as f64 * 0.5;
            let p = m.on_onset(t, -6.0);
            m.on_offset(p, t + 0.45, -6.0, None);
            m.on_level(t, level);
        }
        m.on_onset(0.25, -6.0); // An extra note without a level yet.
        m.update(2.0);
        let s = m.stats();
        assert_eq!(s.level_reference_db, Some(-20.0));
        let rel: Vec<f32> = s.note_levels.iter().map(|n| n.rel_db).collect();
        assert_eq!(rel, [0.0, 6.0, -6.0]);
        assert_eq!(s.note_levels[1].time, 0.5);
        assert_eq!(s.levels_db.len() + s.accent_levels_db.len(), 3);
        assert!(
            s.levels_db
                .iter()
                .chain(&s.accent_levels_db)
                .any(|&l| l == -26.0)
        );
    }
}
