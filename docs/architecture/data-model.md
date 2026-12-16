# Data model

## Core types

```rust
// bg-core/src/plan.rs
pub struct BarPlan {
    pub index: i64,  // negative = count-in
    pub start: f64, pub duration: f64, pub bpm: f32, pub beats: u32,
    pub sig: TimeSignature, pub steps_per_beat: u32, pub muted: bool,
    pub clicks: Vec<PlannedClick>, pub notes: Vec<PlannedNote>,
}
// PlannedNote is { time, len, accent }, in seconds.

// bg-core/src/scoring.rs
pub enum Grade { Good, Ok, Poor, Missed }           // ordered; is_hit = Good | Ok
pub enum GradeMode { Combined, Separate }
pub struct Expected {
    pub bar: i64, pub bpm: f32, pub time: f64, pub len: f64,
    pub accent: bool, pub window: f64,
}
pub struct Played {
    pub onset: f64, pub offset: Option<f64>, pub peak_db: f32,
    pub level_db: Option<f32>,    // attack loudness, see Loudness
    pub freq: Option<f32>, pub harmony: Option<f32>,
    pub matched: Option<usize>,   // None = extra note
}
pub struct Outcome {
    pub played: Option<usize>, pub timing_ms: Option<f32>,
    pub length_ratio: Option<f32>, pub harmony: Option<f32>,
    pub harmony_grade: Option<Grade>, pub grade: Option<Grade>,
}
pub struct BarInfo { pub index: i64, pub start: f64, pub duration: f64, pub bpm: f32 }
pub struct Matcher {
    pub thresholds: ScoringThresholds, pub bars: Vec<BarInfo>,
    pub harmony_enabled: bool, pub grade_mode: GradeMode,
    pub expected: Vec<Expected>, pub outcomes: Vec<Outcome>, pub played: Vec<Played>,
    pub noise: Vec<Noise>,   // string noise { onset, offset, peak_db }: review only
    /* private: first_open, now */
}

// bg-exercises/src/timing_session.rs
pub struct TimingShared { pub bars: Vec<BarPlan>, pub matcher: Matcher, pub running: bool, pub bpm: f32 }

// bg-core/src/session.rs: SessionConfig { tempo, time_sig, key: Scale, groove, .. }
// `key` is every exercise's key (set in the toolbar): Basic chords' scale and the score's
// key signature.

// bg-exercises/src/accompaniment/piano.rs
pub struct ChordSpan { pub start: f64, pub end: f64, pub step: usize, pub chord: Chord, pub voicing: Vec<u8> }
pub struct PianoNote { pub time: f64, pub len: f64, pub midi: u8 }
pub struct ChordShared { pub chart: ChordChart, pub spans: Vec<ChordSpan>, pub piano: Vec<PianoNote> }

// bg-core/src/harmony/mod.rs
pub struct Scale { pub root: u8, pub mode: Mode }
pub struct ChordSpec { pub degree: usize, pub size: u8, pub alter: i8, pub quality: Option<Quality> }
pub enum Quality { Major, Minor, Dominant, Diminished, HalfDiminished, Augmented }
pub struct Chord { pub degree: usize, pub alter: i8, pub triad: [u8; 3],
                   pub seventh: Option<u8>, pub colours: Vec<(u8, u8)> }

// bg-core/src/harmony/chart.rs
pub struct ChordChart { pub chords: Vec<Chord>, pub changes: Vec<(f32, usize)>, pub len: f32 }

// bg-core/src/notebook.rs
pub struct EntryData { sig, tempo, key, bars, notes, chords, trim, colour, notes_text, audio, source }
pub struct EntryNote { pos, len, midi: Option<u8>, accent } // ticks
pub struct ChordMark { pos, chord: ChordSpec }               // ticks, key-relative
pub struct EntryAudio { file: String, offset: f64 }
pub trait ChordChecker: Sync {
    fn id(&self) -> &'static str; fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn score(&self, pc: u8, chord: &Chord, scale: &Scale) -> f32;
}
```

`Chord` has `tones()` (root first), `contains()`, `is_chord_tone()`, `interval()`,
`name()` and `roman()`. `Scale` has `pitch_classes()`, `contains()`, `chord()` and
`realize()`. The checkers are `RootOnly`, `ChordTones` and `ChordOrScale`.

`SessionConfig` and `Scale` derive `Serialize`. `BarPlan`, `ClickKind`, `Expected`,
`Played`, `Outcome`, `Chord`, `ChordSpan`, `PianoNote` and `SoundEvent` don't, and
`bg-sound` has no serde dependency.

## Time bases: don't mix these

| Value | Base |
|---|---|
| `BarPlan`, `Expected`, `Played`, `ChordSpan`, `PianoNote` | Absolute transport seconds |
| `BarStats.start` | Relative to the session start |
| `NoteEvent.sample` | Input samples since `Analysis` was created |
| `BarNote.pos` / `len` (`groove.rs`) | Ticks, `PPQ = 960` |
| `EntryNote.pos` / `len`, `ChordMark.pos`, `EntryData.trim` | Ticks from the notebook entry's start, `PPQ = 960` |
| `ChordChart.changes` / `len` | Beats from the chart's start |

Transport time resets when the output stream is rebuilt.

## Planning

- `Planner::next_bar` turns a groove into `BarPlan`s. Ticks are dropped at that point:
  `PlannedNote` keeps only seconds. They can be recovered from `bar.start` and
  `bar.duration / beats`, since tempo only changes at bar starts.
- `TempoRamp { enabled, target, step, every }` steps the tempo at bar boundaries only,
  decided when the bar is planned (up to ~2 bars ahead). There are no continuous ramps.
- `Trigger::Success` depends on performance, and `new_seed_each_start` changes the seed.
  To replay a session, use logged data, not a re-run of `Planner`.
- `bpm` refers to the signature's beat unit. Each `BarPlan` carries its `sig` and
  `steps_per_beat` (from `SessionConfig.time_sig` and `.groove`).
- The UI shows bar `index + 1`.

## Targets

`Expected` notes come from `TimingSession::tick`, not straight from `BarPlan.notes`.
`merge_targets` combines the groove's notes with the attacks `Accompaniment::plan_bar`
returns: grid times, before humanize, anticipations included. Attacks within a quarter of
a grid step of a groove note merge into it. Basic chords' `ScoringOptions { groove, piano,
chord_tones }` (in the preset) maps to `AccompanimentScoring { groove, hits, harmony }`.
The groove click always plays from `bar.notes`, and `shared.bars` keeps the original bar.
With no targets, every note is an extra, `bar_rate` is `None` and success-triggered ramps
never fire. `timing_session::preview_targets` does the same merge for the preview grid,
using `accompaniment::preview_targets`, which leaves out the random anticipations.

## Extended numerals

`ChordSpec` is key-relative: a scale degree, a size (`3`–`7` stacked thirds), an optional
chromatic `alter` of the root, and an optional `Quality`. Without an `alter` or quality a
chord is diatonic and `Scale::realize` behaves exactly as before. An altered root without
a marker reads as major (`bII`, `bVII`); an explicit quality takes its triad and seventh
from a fixed table, and its colours from the natural 9/11/13 above the root, minus the
existing avoid rules. `parse_progression` writes `b`/`#`, the numeral, a marker
(`maj`/`M`, `m`, `dom`, `dim`/`°`/`o`, `ø`, `aug`/`+`) and the size. A marker that matches
the scale's own chord is stored as `None`, so the library progressions still parse to
plain specs. `ChordSpec::label` is the parseable token (the notebook's chord field);
`Chord::roman` is the display form used by Basic chords and now prefixes `b`/`#`.
`ChordSpec::from_tones` recovers a spec from a chord's pitch classes, taking the size from
the highest extension present so a colour dropped by an avoid rule doesn't shrink it.

## Notebook (`bg-core/src/notebook.rs`)

An entry is a preset envelope with `exercise = "notebook"` and `EntryData` in `data`; the
envelope carries the uuid, name, description, tags and dates. The notebook is one preset
root, `<data dir>/notebook`, scanned like any other exercise.

- Notes and chords are ticks from the entry start. `capture` turns the review's built
  score into an entry: matched pitches from `Played.freq`, ghost notes with `midi: None`,
  ties merged, rests dropped, and chord marks from the `ScoreChord`s (key-relative).
- `render` lays the trimmed region out as whole bars at any tempo and key; `render_all`
  lays out every bar for the editor, ignoring the trim (the trim is drawn as a dimmed
  region there). Both share the same body. Pitches are mapped with `map_pitch` (the same
  degree and chromatic offset in the target scale; another root and mode changes the
  scale degree, another mode on the same root re-spells it) and the whole riff is lifted
  by octaves so no note is below open E. The `Matcher` holds one `Expected` and one
  matched `Played` per note, so `score::build` writes it exactly.
- `chart` is the trimmed loop as a `ChordChart` (changes at any beat, `len` in beats).
- `targets_for_bar` maps the bar's notes to seconds and skips ghost notes; there are none
  in a count-in.
- `Edit` / `apply` are the editor's only writes: notes stay sorted and inside the bars,
  lengths stop at the next note (one voice), trim is non-destructive, transposition maps
  every note and changes the key, and shrinking the bar count drops what falls outside.

`bg-exercises::accompaniment` re-exports `ChordChart` and `Target`. `ChordAccompaniment`
comps a chart: `segments` may change anywhere in a bar, `bar_hits` re-attacks at those
changes, and the chart-slot counter keeps the voice leading and held chords working.
`PitchedTargets` hands out `Target`s (`time`, `len`, `accent`, `midi`), optionally plays
them as piano notes on `Slot::Instrument`, and optionally drives a backing whose own
targets are ignored; it judges against the nearest target (`pitch_score`: 1 the note, 0.5
another octave, 0 otherwise). Basic scales uses it with its `Walker`; Notebook practice
uses the entry. `PianoSettings` adds `velocity` (a scale for every comp hit),
`play_targets` and `target_velocity` (the piano's target notes).

## Grading (`bg-core/src/scoring.rs`)

- `on_onset` takes the nearest target that's free or held by a note further from it, so
  string noise just before a note can't keep the note from its target.
- `regrade` takes the worst of timing, length and (in Combined mode) harmony.
- Default thresholds: good 12 ms, ok 30 ms, window 150 ms, length 0.3 / 0.6. Whether
  length is scored comes from the preset (`SessionConfig.score_length`), which
  `TimingSession::new` copies into `ScoringThresholds.score_length`. The tolerances are
  global.
- Each note's window is clamped to half the distance to its neighbours.
- `Missed` is set in `update` once the window passes with nothing played.
- A note with no pitch at its offset is a ghost note (a muted pluck): `length_ratio`
  stays `None`, so only its timing is graded.
- Extra notes have no grade. The beatgrid draws them red.

## Pitch and harmony

- **`Expected` has no pitch.** It is rhythm only. Pitches are judged by an
  `Accompaniment`: in Basic chords against the current chord, in Basic scales against
  the scale note given to each groove note.
- Basic scales (`basic_scales/`) is Basic timing with `Kind::Scales`: its
  `PitchedTargets` plays nothing of its own. Its `Walker` gives the groove's notes
  (count-in excluded) their pitches bar by bar, and they're returned as hits: the session
  runs with `basic_scales::scoring()` (`groove: false, hits: true`), so the walker, not
  the groove, decides what's scored. Targets are logged as
  `Target { time, len, accent, midi }` in `TargetShared` (trimmed at stop). `judge` scores
  against the nearest target, so a wrong note grades Poor through the harmony path.
- Notebook practice (`basic_chords`' `Kind::Notebook`) uses the same `PitchedTargets`
  with the entry's `targets_for_bar` as its source. Its backing is a `ChordAccompaniment`
  over the entry's `ChordChart`; ghost notes are not targets. The pitch is judged when
  `NotebookSettings.score_pitch` is on. With `BasicChordsData.piano.play_targets`, the
  piano plays the targets on `Slot::Instrument` at `target_velocity` and the piano's
  gain, so the notebook screen's playback hears the riff and the chords toggle only
  chooses whether the backing is built.
- `ScaleSettings` (`BasicTimingData.scales`, absent in Basic timing's presets):
  `up()` is every `step`th note of the scale on the key's root, from the root at or
  above open E plus `start` octaves, over `octaves` octaves to the top root. `runs()`
  turns it into the runs played in turn by `direction` (Up, Down, UpDown). Without
  `whole_bars` that's one run looped (UpDown doesn't repeat the turning notes). With
  `whole_bars` ("root to root") each run is one pass root to root (the top root added
  if `step` skips it), UpDown alternates an up and a down run, and the walker holds a
  run's last note to its bar's end (a long target; the groove notes after it aren't
  targets) and starts the next run on the next bar. The groove click still sounds them.
  `scale: Option<ScaleDef>` is the preset's own copy (name and intervals, cleaned up by
  `intervals()` since files can say anything); `None` is the key's mode. The menu
  copies one in from `BUILT_IN` or the user's `ScaleLibrary` (settings id
  `basic_scales`, edited on the Basic scales preferences page) and can change its
  degrees for that preset alone. Changing anything but the tuning drops the results.
- `Played.freq` is the only pitch data. It's stored as soon as early pitch detection
  reports, with or without an accompaniment. Convert with `music.rs::freq_to_midi(freq, a4)`.
  `a4` comes from `TunerPrefs`. `freq` can stay `None`.
- `harmony` is the checker's score: 1 chord tone, 0.5 passing, 0 clash. `harmony_grade`
  maps it to Good, Ok or Poor.
- The degree played isn't stored. Derive it from the chord at
  `timing_session.rs::judge_time`: the target's time when matched, otherwise 30 ms after
  the onset, so a note played just before a chord change counts for the new chord.
- With `harmony` off (`AccompanimentScoring`), the matcher has `harmony_enabled = false`
  and pitches are stored but never judged.
- `stats().harmony` counts matched notes, plus extras whose pitch was judged. The
  "unknown" bucket only counts matched notes.
- `music.rs::note_name` is sharps only. `PPQ = 960`.

## Loudness

- `Played.peak_db` is the sample peak: from the onset hop, then the note's peak at
  note-off. `Played.level_db` is the attack loudness (audio.md, Input levels), set by
  `Matcher::on_level`, which finds the note by onset (within 5 ms, among the last
  four), since the level can come after the next onset.
- A note's relative level is `Played::relative_db(reference)`, ± dB from
  `Matcher::level_reference()`: the median `level_db` of the notes played so far (count-in
  excluded, extras included). Live, the reference moves as the session goes on.
- `SessionStats.levels_db` / `accent_levels_db` (Level σ, Accent Δ and the level
  histogram) use `Played::loudness_db`: `level_db`, or `peak_db` without one.
  `note_levels` (`NoteLevel { time, rel_db, accent, grade }`, time from the session
  start like `BarStats.start`) and `level_reference_db` feed the dynamics plot.
- The report JSON has `level_db` on each played note from format 2.

## Score (`bg-core/src/score.rs`)

`score::build(&ScoreInput)` turns bars and played notes into `ScoreBar`s of notes and
rests. It's pure, so all notation rules are tested there and painters stay simple.

- Noteheads sit on a musical grid, not at the played time and not on the exercise's
  grid. A matched note starts at its target. Every beat picks the simplest of
  `SUBDIVISIONS` (quarter, eighth, sixteenth, triplet, sextuplet) that fits its notes
  within `FIT_TOLERANCE`, and extras round to that. A lone note can't make a tuplet.
- Notes never swap order: an extra is placed between its neighbours in playing order.
  If its position is taken it moves by the smallest step. Pitchless notes are ghost
  notes (x noteheads) and are placed like any other; string noise never reaches the
  score (see audio.md, hold stage).
- Lengths come from the playing, not the target. A note held for `LEGATO` of the way to
  the next one reaches it, so small gaps aren't rests; otherwise it rounds to eighths,
  or a sixteenth if short. While still sounding, a matched note shows its target's length.
- Positions are ticks: `Grid.tpb` per beat, enough for every subdivision.
- One voice: a note ends where the next starts. Ties split notes at barlines and where
  no single value fits. Parts of tuplet beats are written as tuplets, whole beats
  plainly. Rests finish their beat first.
- Bass is written an octave up. `StaffPitch.pos` counts lines and spaces from the bottom
  line (written G2): open E is -2, open G 7.
- Key signature from `ScoreInput.scale` (`KeySignature::of`, via the parent major).
  `Spelling` gives the key's own notes its letters (C flat in G flat major) and the
  rest sharps or flats as the signature is; sharps when there's no scale.
  `apply_key` writes a sign only where a note differs from the signature or an earlier
  sign on that line or space in the bar (naturals included); tied continuations
  carry none.
- `clash` means the note's harmony score grades Poor and the note isn't a tone of the
  chord where it's written. Without chords nothing clashes.
- `chord_marks` stack the chord where the note is written within an octave from the
  nearest root at or below the note. The written time can differ from the judged one
  (`judge_time`): a note played just before a chord change may be written after it. `ScoreChord` is the neutral chord form, since bg-core can't name `ChordSpan`.
- `until` stops rests at the current time for the live view.
- Upcoming targets (Basic scales, `LiveScore.targets`) aren't part of `build`: the live
  view draws those at or after now as ghost noteheads (`ScoreView.ghosts`, no stems or
  rhythm) at their target time. `target_pitch` gives each its own sign against the key
  signature, a natural included, since nothing carries through the bar for them.

## What survives a session

Everything lives in memory and is replaced by `SessionLogic::start`. It's hidden when
the config changes (`has_results = false`).

- `shared.bars` keeps all bars started before the stop, count-in included. Clicks after
  the stop moment stay listed in them.
- `matcher.bars` excludes count-in and isn't trimmed at stop.
- `expected` and `outcomes` are truncated at stop. `played` is kept whole, minus
  count-in notes, which are dropped on arrival.
- `ChordShared.spans` and `piano` are trimmed at stop, but notes aren't shortened.
  An anticipated chord (pushed an eighth before the bar line) gets its own span from
  the push, which the next bar extends, so the strip, chord band and harmony judging
  change with the piano.
  `PianoNote` has no velocity or gain.
- Groove-click notes aren't logged. Which sounds were used and the master gain live in
  `SoundConfig`, not per session.

## Pitfalls

- `Matcher::truncate_expected` clears `played[].matched` values past the cut, but still
  prefer `.get(i)` on matcher indices.
- The worker takes the timing lock and the chords lock separately (`TimingSession::judge`
  releases one before the other). Never hold both: take chord data first and release it.
- `shared.running = false` happens inside `stop`, before the accompaniment trims chords.
  Wait for `!engine.session_running()` before reading final session data.
