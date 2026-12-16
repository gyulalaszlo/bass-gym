//! The accompaniment: a comping piano driven by a [`ChordChart`], and pitched targets
//! with optional piano target notes and backing. Everything here that touches the engine
//! or the UI; the chart and the target notes themselves live in `bg-core`.

pub mod piano;
pub mod settings;
pub mod targets;
pub mod view;

pub use bg_core::harmony::ChordChart;
pub use bg_core::plan::{Target, at, pitch_score, planned};
pub use piano::{
    ChordAccompaniment, ChordShared, ChordSpan, PianoNote, SharedChords, bar_hits, lock_chords,
    preview_targets,
};
pub use settings::PianoSettings;
pub use targets::{PitchedTargets, SharedTargets, TargetShared, lock_targets, scoring};
pub use view::{KeyboardOptions, Piano};
