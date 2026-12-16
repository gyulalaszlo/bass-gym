//! What the notebook asks of the store and the engine. The only code here that touches
//! either.

use std::path::{Path, PathBuf};

use bg_audio::{AudioEngine, Recording, ReplayHandle};
use bg_core::GradeMode;
use bg_core::notebook::{self, EntryData};
use bg_core::preset::{self, PresetEnvelope, PresetStore};
use bg_core::session::{AutoStop, ClickConfig, Span, StopCondition, Trigger};
use bg_core::{ScoringThresholds, SessionConfig};
use bg_exercises::accompaniment::{PianoSettings, SharedChords, SharedTargets};
use bg_exercises::basic_chords::{BasicChordsData, NotebookSettings, notebook_session};
use bg_exercises::timing_session::{self, SharedTiming, lock};
use bg_ui::kit::Emit;
use uuid::Uuid;

use super::msg::Msg;

pub enum Effect {
    Save {
        path: PathBuf,
        envelope: Box<PresetEnvelope>,
    },
    Rescan {
        dir: Option<PathBuf>,
    },
    CreateFolder {
        dir: Option<PathBuf>,
        rel: PathBuf,
    },
    RenameFolder {
        dir: Option<PathBuf>,
        rel: PathBuf,
        name: String,
    },
    DeleteFolder {
        dir: Option<PathBuf>,
        rel: PathBuf,
    },
    Move {
        dir: Option<PathBuf>,
        path: PathBuf,
        root: usize,
        folder: PathBuf,
    },
    Delete(PathBuf),
    Play(Box<PlayRequest>),
    Stop,
    Practice(Uuid),
}

pub struct PlayRequest {
    pub entry: EntryData,
    /// The clip next to the entry's JSON, and the seconds into it where tick 0 falls.
    pub audio: Option<(PathBuf, f64)>,
    pub click: bool,
    pub chords: bool,
    pub a4: f32,
}

pub fn run(effect: Effect, engine: &mut AudioEngine, out: &mut Emit<Msg>) {
    match effect {
        Effect::Save { path, envelope } => {
            let result = preset::save(&path, &envelope).map_err(|e| e.to_string());
            out.send(Msg::StoreDone(result));
        }
        Effect::Rescan { dir } => {
            let scan = store_dir(dir.as_deref())
                .map(|s| notebook::scan(&s))
                .unwrap_or_default();
            out.send(Msg::Scanned(scan));
        }
        Effect::CreateFolder { dir, rel } => {
            let result = store_dir(dir.as_deref())
                .map(|s| s.create_folder(0, &rel).map(|_| ()))
                .unwrap_or(Ok(()))
                .map_err(|e| e.to_string());
            out.send(Msg::StoreDone(result));
        }
        Effect::RenameFolder { dir, rel, name } => {
            let result = store_dir(dir.as_deref())
                .map(|s| s.rename_folder(0, &rel, &name).map(|_| ()))
                .unwrap_or(Ok(()))
                .map_err(|e| e.to_string());
            out.send(Msg::StoreDone(result));
        }
        Effect::DeleteFolder { dir, rel } => {
            let result = store_dir(dir.as_deref())
                .map(|s| s.delete_folder(0, &rel))
                .unwrap_or(Ok(()))
                .map_err(|e| e.to_string());
            out.send(Msg::StoreDone(result));
        }
        Effect::Move {
            dir,
            path,
            root,
            folder,
        } => {
            let result = store_dir(dir.as_deref())
                .map(|s| s.move_file(&path, root, &folder).map(|_| ()))
                .unwrap_or(Ok(()))
                .map_err(|e| e.to_string());
            out.send(Msg::StoreDone(result));
        }
        Effect::Delete(path) => {
            let result = preset::delete(&path).map_err(|e| e.to_string());
            out.send(Msg::StoreDone(result));
        }
        Effect::Play(request) => play(*request, engine, out),
        Effect::Stop => {
            engine.stop_session();
            engine.release_replay();
            out.send(Msg::Stopped);
        }
        Effect::Practice(id) => out.send(Msg::PracticeReady(id)),
    }
}

fn store_dir(dir: Option<&Path>) -> Option<PresetStore> {
    dir.map(|d| notebook::store(&d.join("notebook")))
}

/// Builds a recording of one pass through the entry (its clicks, and the clip) and plays
/// it through the existing replay path.
fn play(request: PlayRequest, engine: &mut AudioEngine, out: &mut Emit<Msg>) {
    let entry = &request.entry;
    let loop_bars = entry.loop_bars().max(1);
    let bar_seconds = entry.sig.num.max(1) as f64 * 60.0 / entry.tempo.max(1.0) as f64;
    let cfg = SessionConfig {
        tempo: entry.tempo,
        time_sig: entry.sig,
        key: entry.key,
        count_in_bars: 0,
        click: ClickConfig {
            enabled: request.click,
            ..Default::default()
        },
        auto_stop: AutoStop {
            enabled: true,
            when: StopCondition::Trigger(Trigger::After(Span::Bars(loop_bars))),
            ..Default::default()
        },
        ..Default::default()
    };
    let timing = SharedTiming::default();
    let data = BasicChordsData {
        session: cfg,
        notebook: Some(NotebookSettings {
            entry: None,
            score_pitch: false,
        }),
        piano: PianoSettings {
            // The riff is heard as piano target notes. The backing is left out when the
            // chords toggle is off, since both share the instrument slot.
            play_targets: true,
            target_velocity: 0.8,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut logic = notebook_session(
        entry,
        &data,
        request.a4,
        1,
        GradeMode::Combined,
        ScoringThresholds::default(),
        timing.clone(),
        SharedChords::default(),
        SharedTargets::default(),
        request.chords,
    );
    let sounds = timing_session::offline_sounds(&mut logic, 120.0);
    let bar0 = lock(&timing).bars.first().map_or(0.3, |b| b.start);
    let end = bar0 + loop_bars as f64 * bar_seconds + 0.5;
    let audio = request.audio.and_then(|(path, offset)| {
        bg_report::read_clip(&path)
            .ok()
            .map(|clip| (clip, bar0 - offset))
    });
    let recording = Recording::from_clip(audio, sounds, end);
    // The instrument slot carries the riff, so it must always play; the backing is
    // chosen above, at start.
    let handle = ReplayHandle::new(request.click, true);
    if engine.start_replay(&recording, bar0, end, 1.0, handle.clone()) {
        out.send(Msg::PlayStarted(handle));
    } else {
        out.send(Msg::PlayFailed("Audio isn't running".into()));
    }
}
