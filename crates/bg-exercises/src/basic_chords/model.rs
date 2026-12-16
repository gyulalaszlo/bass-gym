//! What Basic chords knows: its preset data, what it read from the outside world this
//! frame, and the state of its latest session.

use std::path::PathBuf;
use std::time::SystemTime;

use bg_core::notebook::EntryData;
use bg_core::{GradeMode, ScoringThresholds};
use bg_ui::recording::SessionCapture;
use bg_ui::view::ViewPrefs;
use bg_ui::views::results::ResultsTab;
use bg_ui::views::review::Review;
use bg_ui::views::tap_tempo;
use uuid::Uuid;

use super::data::BasicChordsData;
use crate::accompaniment::{SharedChords, SharedTargets};
use crate::timing_session::SharedTiming;

/// Which exercise this is: the chord player, or Notebook practice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Chords,
    Notebook,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Self::Chords => "diatonic_chords",
            Self::Notebook => "notebook_practice",
        }
    }
}

/// What `sync` read from the outside world this frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// A session of this exercise is running (the engine and the worker agree).
    pub running: bool,
    /// The audio output runs, so a session can start.
    pub clock_running: bool,
    /// Transport time, in seconds.
    pub clock_now: f64,
    pub view: ViewPrefs,
    /// Reference tuning, in Hz.
    pub a4: f32,
    pub scoring: ScoringThresholds,
    /// How chord fit counts in a grade (Basic chords' preferences).
    pub grade_mode: GradeMode,
    /// Most audio a session's recording keeps.
    pub max_recording_bytes: usize,
    /// The running session's input levels in the beat grid's view.
    pub levels: Vec<bg_audio::TimedBin>,
    /// A seed from the wall clock, for "New each start".
    pub wall_seed: u64,
}

pub struct Model {
    pub kind: Kind,
    pub data: BasicChordsData,
    /// Written by the session on the worker thread; read through `lock`.
    pub timing: SharedTiming,
    /// Written by the accompaniment; read through `lock_chords`. Lock it before
    /// `timing` when both are needed, and one at a time where possible.
    pub chords: SharedChords,
    /// Notebook practice's pitched targets.
    pub targets: SharedTargets,
    /// The notebook entry `sync` last tried to load, and the loaded entry itself.
    pub loaded_entry: Option<Uuid>,
    pub notebook: Option<(EntryData, String)>,
    /// Where the entry was loaded from, and its file's mtime then.
    pub notebook_path: Option<PathBuf>,
    pub notebook_modified: Option<SystemTime>,
    /// Copy the entry's tempo, key and signature into the session once it loads.
    pub pending_entry_defaults: bool,
    /// Why the notebook entry can't be used, if it can't.
    pub notebook_error: Option<String>,
    pub frame: Frame,
    /// A session ran since the last configuration change, so its results are shown.
    pub has_results: bool,
    /// The results dialog is open.
    pub show_results: bool,
    /// Seed of the last started session.
    pub run_seed: Option<u64>,
    /// Why the last start failed.
    pub error: Option<String>,
    pub capture: SessionCapture,
    /// The Score + Audio tab: a sub-program whose messages and effects this exercise
    /// routes (`Msg::Review`, `Effect::Review`).
    pub review: Option<Review>,
    pub results_tab: ResultsTab,
    /// The toolbar's tap-tempo button (its messages are routed: `Msg::Tap`).
    pub tap: tap_tempo::State,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            kind: Kind::default(),
            data: BasicChordsData::default(),
            timing: SharedTiming::default(),
            chords: SharedChords::default(),
            targets: SharedTargets::default(),
            loaded_entry: None,
            notebook: None,
            notebook_path: None,
            notebook_modified: None,
            pending_entry_defaults: false,
            notebook_error: None,
            frame: Frame::default(),
            has_results: false,
            show_results: false,
            run_seed: None,
            error: None,
            capture: Default::default(),
            review: None,
            results_tab: Default::default(),
            tap: Default::default(),
        }
    }
}
