//! Reading the outside world (engine, worker state, settings) into messages, once a
//! frame. The only part of Basic chords that reads it.

use std::time::SystemTime;

use bg_core::notebook::{self, EntryData};
use bg_core::score::ScoreChord;
use bg_ui::ExerciseCtx;
use bg_ui::recording::RecordingPrefs;
use bg_ui::view::ViewPrefs;
use bg_ui::views::review::{self, ReviewInput, report_settings};
use bg_ui::views::tuner::TunerPrefs;

use super::model::{Frame, Kind, Model};
use super::msg::{LoadedEntry, Msg};
use super::prefs::BasicChordsPrefs;
use crate::accompaniment::lock_chords;
use crate::live_wave;
use crate::timing_session::lock;

/// This frame's reading, and the recording if it just arrived.
pub fn sync(m: &Model, ctx: &ExerciseCtx) -> Vec<Msg> {
    let engine = &*ctx.engine;
    let clock = engine.clock();
    let wall_seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    let running = engine.session_running() && lock(&m.timing).running;
    let view: ViewPrefs = ctx.settings.get(ViewPrefs::ID);
    let levels = if running {
        live_wave::fetch(engine, &m.timing, clock.now(), 1.0, view.zoom_factor())
    } else {
        Vec::new()
    };
    let mut msgs = vec![Msg::Frame(Frame {
        running,
        clock_running: clock.is_running(),
        clock_now: clock.now(),
        view,
        a4: ctx.settings.get::<TunerPrefs>(TunerPrefs::ID).a4,
        scoring: ctx.scoring.clone(),
        grade_mode: ctx
            .settings
            .get::<BasicChordsPrefs>(BasicChordsPrefs::ID)
            .grade_mode,
        max_recording_bytes: ctx
            .settings
            .get::<RecordingPrefs>(RecordingPrefs::ID)
            .max_bytes(),
        levels,
        wall_seed,
    })];
    if m.kind == Kind::Notebook {
        let entry = m.data.notebook.as_ref().and_then(|s| s.entry);
        if needs_reload(m, entry, running) {
            msgs.push(load_entry(entry, ctx));
        }
    }
    if let Some(id) = m.capture.pending()
        && let Some(r) = engine.take_recording(id)
    {
        msgs.push(Msg::Recorded(r));
    }
    msgs
}

/// What the review needs, once the session has fully ended and its recording is in.
/// Runs after [`sync`]'s messages are handled, so it sees their outcome.
pub fn review(m: &Model, ctx: &ExerciseCtx) -> Option<Msg> {
    if m.review.is_some() || !m.has_results || ctx.engine.session_running() {
        return None;
    }
    let recording = m.capture.recording()?.clone();
    // One lock at a time: chords first, then timing.
    let chords: Vec<ScoreChord> = lock_chords(&m.chords)
        .spans
        .iter()
        .map(|s| ScoreChord {
            start: s.start,
            end: s.end,
            tones: s.chord.tones(),
            label: m.data.chord_label(&s.chord),
        })
        .collect();
    let preset = serde_json::to_value(&m.data).unwrap_or_default();
    let settings = report_settings(ctx, preset);
    let shared = lock(&m.timing);
    Some(Msg::ReviewReady(Box::new(ReviewInput {
        bars: shared.bars.clone(),
        matcher: shared.matcher.clone(),
        chords,
        scale: Some(m.data.session.key),
        a4: m.frame.a4,
        recording,
        exercise: m.kind.id().to_owned(),
        exercise_name: match m.kind {
            Kind::Chords => "Basic chords",
            Kind::Notebook => "Notebook practice",
        }
        .into(),
        notebook: ctx.data_dir.map(|d| d.join("notebook")),
        settings,
    })))
}

/// Whether this frame should (re)read the selected notebook entry: its id changed, or
/// its file changed on disk. A failed load records the attempted id, so a missing file
/// doesn't rescan every frame.
fn needs_reload(m: &Model, entry: Option<uuid::Uuid>, running: bool) -> bool {
    let id_changed = entry != m.loaded_entry;
    // While a session runs the session already has its notes; otherwise one metadata
    // call notices an edit before the next start.
    let changed = !running
        && entry.is_some()
        && !id_changed
        && match (&m.notebook_path, m.notebook_modified) {
            (Some(path), Some(modified)) => std::fs::metadata(path)
                .and_then(|m| m.modified())
                .map_or(true, |time| time != modified),
            _ => false,
        };
    entry.is_some() && (id_changed || changed)
}

/// Reads notebook entry `id` (or reports why it can't be read).
fn load_entry(id: Option<uuid::Uuid>, ctx: &ExerciseCtx) -> Msg {
    let Some(id) = id else {
        return Msg::EntryLoaded(Err("Pick a notebook entry".into()));
    };
    let Some(dir) = ctx.data_dir else {
        return Msg::EntryLoaded(Err("No notebook folder".into()));
    };
    let store = notebook::store(&dir.join("notebook"));
    let scan = notebook::scan(&store);
    let Some(preset) = scan.presets.iter().find(|p| p.envelope.id == id) else {
        return Msg::EntryLoaded(Err(
            "The notebook entry was deleted or moved out of the notebook".into(),
        ));
    };
    match serde_json::from_value::<EntryData>(preset.envelope.data.clone()) {
        Ok(data) => {
            let modified = std::fs::metadata(&preset.path)
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            Msg::EntryLoaded(Ok(LoadedEntry {
                data,
                name: preset.envelope.name.clone(),
                path: preset.path.clone(),
                modified,
            }))
        }
        Err(e) => Msg::EntryLoaded(Err(format!("Can't read the notebook entry: {e}"))),
    }
}

/// The review's own reading of the engine, before it shows.
pub fn review_sync(m: &Model, ctx: &ExerciseCtx) -> Vec<Msg> {
    m.review.as_ref().map_or_else(Vec::new, |r| {
        review::sync(r, ctx.engine)
            .into_iter()
            .map(Msg::Review)
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::basic_chords::data::NotebookSettings;

    #[test]
    fn a_failed_entry_load_is_not_retried_on_later_frames() {
        let mut m = Model::default();
        m.kind = Kind::Notebook;
        let id = uuid::Uuid::new_v4();
        m.data.notebook = Some(NotebookSettings {
            entry: Some(id),
            ..Default::default()
        });
        m.loaded_entry = None;
        assert!(needs_reload(&m, Some(id), false), "the first frame loads");
        // `Msg::EntryLoaded(Err(..))` records the attempted id and no path.
        m.loaded_entry = Some(id);
        assert!(!needs_reload(&m, Some(id), false));
        assert!(!needs_reload(&m, Some(id), false));
    }
}
