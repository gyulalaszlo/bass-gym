//! What Basic chords asks of the engine. The only code here that drives it.

use bg_audio::AudioEngine;
use bg_core::harmony::{self, Chord, ChordChart};
use bg_core::notebook::EntryData;
use bg_core::{GradeMode, ScoringThresholds};
use bg_ui::kit::Emit;
use bg_ui::views::review;

use super::data::BasicChordsData;
use super::msg::Msg;
use crate::accompaniment::{PitchedTargets, SharedChords, SharedTargets};
use crate::timing_session::{AccompanimentScoring, SharedTiming, TimingSession};

pub enum Effect {
    Start(Box<Start>),
    Stop,
    /// The review's own effects, routed here.
    Review(review::Effect),
}

/// A session to start, recorded: everything [`session`] needs.
pub struct Start {
    pub data: BasicChordsData,
    pub progression: Vec<Chord>,
    pub seed: u64,
    pub a4: f32,
    pub grade_mode: GradeMode,
    pub scoring: ScoringThresholds,
    pub timing: SharedTiming,
    pub chords: SharedChords,
    pub targets: SharedTargets,
    /// Notebook practice's entry, when this is that Kind.
    pub notebook: Option<EntryData>,
    pub max_recording_bytes: usize,
}

/// The session's logic: the timing session with the comping piano player. Also used to
/// run a made-up session offline.
pub fn session(s: &Start) -> TimingSession {
    if let Some(entry) = &s.notebook {
        return notebook_session(
            entry,
            &s.data,
            s.a4,
            s.seed,
            s.grade_mode,
            s.scoring.clone(),
            s.timing.clone(),
            s.chords.clone(),
            s.targets.clone(),
            true,
        );
    }
    let d = &s.data;
    let chart = ChordChart::uniform(
        s.progression.clone(),
        d.session.time_sig.num.max(1) as f32,
        d.chord_length.bars(),
    );
    let acc = d.piano.accompaniment(
        chart,
        d.session.key,
        harmony::checker(&d.checker),
        s.a4,
        s.seed,
        s.chords.clone(),
    );
    TimingSession::with_accompaniment(
        d.session.clone(),
        s.scoring.clone(),
        s.timing.clone(),
        Box::new(acc),
        AccompanimentScoring {
            grade_mode: s.grade_mode,
            groove: d.scoring.groove,
            hits: d.scoring.piano,
            harmony: d.scoring.chord_tones,
        },
    )
}

/// Notebook practice's session: the entry's notes as targets (optionally played by the
/// piano), the entry's chords on the piano, and pitch grading against the targets when
/// `score_pitch` is on.
#[allow(clippy::too_many_arguments)]
pub fn notebook_session(
    entry: &EntryData,
    d: &BasicChordsData,
    a4: f32,
    seed: u64,
    grade_mode: GradeMode,
    thresholds: ScoringThresholds,
    timing: SharedTiming,
    chords: SharedChords,
    targets: SharedTargets,
    backing: bool,
) -> TimingSession {
    let key = d.session.key;
    let settings = d.notebook.clone().unwrap_or_default();
    let mut cfg = d.session.clone();
    // The entry's signature always wins at start.
    cfg.time_sig = entry.sig;
    let source = entry.clone();
    let mut acc = PitchedTargets::new(
        Box::new(move |bar| source.targets_for_bar(bar, key)),
        a4,
        targets,
    );
    if d.piano.play_targets {
        acc = acc.with_played_targets(
            d.piano.target_velocity.clamp(0.1, 1.0),
            d.piano.piano_volume,
        );
    }
    if backing {
        let chart = entry.chart(key);
        if !chart.is_empty() {
            let piano =
                d.piano
                    .accompaniment(chart, key, harmony::checker(&d.checker), a4, seed, chords);
            acc = acc.with_backing(Box::new(piano));
        }
    }
    TimingSession::with_accompaniment(
        cfg,
        thresholds,
        timing,
        Box::new(acc),
        AccompanimentScoring {
            grade_mode,
            groove: false,
            hits: true,
            harmony: settings.score_pitch,
        },
    )
}

pub fn run(effect: Effect, engine: &mut AudioEngine, out: &mut Emit<Msg>) {
    match effect {
        Effect::Start(s) => {
            let logic = session(&s);
            let id = engine.start_recorded(Box::new(logic), s.max_recording_bytes);
            out.send(Msg::Started { id, seed: s.seed });
        }
        Effect::Stop => engine.stop_session(),
        Effect::Review(e) => {
            let mut review_out = Emit::new();
            review::run(e, engine, &mut review_out);
            out.extend_map(review_out, Msg::Review);
        }
    }
}
