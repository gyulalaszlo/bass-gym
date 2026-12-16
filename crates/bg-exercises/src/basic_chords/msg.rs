//! Everything that can happen to Basic chords.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use bg_audio::{Recording, SessionId};
use bg_core::SessionConfig;
use bg_core::notebook::EntryData;
use bg_ui::views::results::ResultsTab;
use bg_ui::views::review::{self, ReviewInput};
use bg_ui::views::tap_tempo;
use uuid::Uuid;

use super::data::BasicChordsData;
use super::model::Frame;
use super::view::config::{piano, progression, scoring};

/// A notebook entry that `sync` read, with what it needs to notice file changes.
pub struct LoadedEntry {
    pub data: EntryData,
    pub name: String,
    pub path: PathBuf,
    pub modified: SystemTime,
}

pub enum Msg {
    // From `sync`: the outside world.
    /// This frame's reading of the engine and settings.
    Frame(Frame),
    /// The latest session's recording arrived.
    Recorded(Arc<Recording>),
    /// What the review needs, once the session has fully ended.
    ReviewReady(Box<ReviewInput>),
    /// For the review (its own messages, routed here).
    Review(review::Msg),

    // From the views.
    /// Start / stop was pressed.
    Transport,
    OpenResults,
    /// The session settings were edited.
    Session(Box<SessionConfig>),
    /// For the tap-tempo button (its own messages, routed here).
    Tap(tap_tempo::Msg),
    Progression(progression::Emission),
    Piano(piano::Emission),
    Scoring(scoring::Emission),
    /// Notebook practice: pick this entry.
    Entry(Uuid),
    /// Notebook practice: the entry loaded (or why it couldn't).
    EntryLoaded(Result<LoadedEntry, String>),
    /// Notebook practice: grade pitch against the riff.
    ScorePitch(bool),
    /// The results dialog opened or closed itself.
    ResultsOpen(bool),
    ResultsTab(ResultsTab),

    // From effects.
    Started {
        id: SessionId,
        seed: u64,
    },

    // From the shell.
    Load(Box<BasicChordsData>),
    /// A made-up session ran offline (debugging aid).
    FakeSession {
        recording: Arc<Recording>,
        open_results: bool,
        /// On the Statistics tab rather than Score + Audio.
        open_stats: bool,
        seed: u64,
    },
}
