//! What the review asks of the engine and the system. The only code here that drives
//! them.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::channel;

use bg_audio::{AudioEngine, Recording, ReplayHandle};
use bg_core::notebook::{self, EntryAudio};
use bg_core::preset::{self, PresetEnvelope};
use bg_report::ReportInput;

use super::msg::Msg;
use crate::folder::open_folder;
use crate::kit::Emit;

/// Level of the recorded bass in a replay.
const BASS_GAIN: f32 = 1.0;

pub enum Effect {
    StartReplay {
        recording: Arc<Recording>,
        from: f64,
        to: f64,
        handle: ReplayHandle,
    },
    /// Stops the running session (the replay).
    Stop,
    /// Frees the playback voice once the replay has stopped.
    Release,
    /// What a running replay plays besides the bass.
    SetReplay {
        handle: ReplayHandle,
        click: bool,
        chords: bool,
    },
    /// Writes a report, on a thread of its own: a long session can take a while to zip.
    Export {
        input: Box<ReportInput>,
        reports: PathBuf,
    },
    OpenFolder(PathBuf),
    /// Saves an entry into the notebook, with the selected audio when given
    /// (`(recording, from, to)`).
    AddToNotebook {
        dir: PathBuf,
        envelope: Box<PresetEnvelope>,
        audio: Option<(Arc<Recording>, f64, f64)>,
    },
}

pub fn run(effect: Effect, engine: &mut AudioEngine, out: &mut Emit<Msg>) {
    match effect {
        Effect::StartReplay {
            recording,
            from,
            to,
            handle,
        } => {
            if engine.start_replay(&recording, from, to, BASS_GAIN, handle.clone()) {
                out.send(Msg::ReplayStarted(handle));
            }
        }
        Effect::Stop => engine.stop_session(),
        Effect::Release => engine.release_replay(),
        Effect::SetReplay {
            handle,
            click,
            chords,
        } => {
            handle.set_click(click);
            handle.set_chords(chords);
        }
        Effect::Export { input, reports } => {
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let result = bg_report::export(&input, &reports).map_err(|e| format!("{e:#}"));
                let _ = tx.send(result);
            });
            out.send(Msg::ExportRunning(rx));
        }
        Effect::OpenFolder(folder) => open_folder(&folder),
        Effect::AddToNotebook {
            dir,
            envelope,
            audio,
        } => {
            let name = envelope.name.clone();
            let result = save_entry(&dir, *envelope, audio).map(|()| name);
            out.send(Msg::NotebookAdded(result));
        }
    }
}

/// Writes the entry (and its clip), returning the preset's name on success.
fn save_entry(
    dir: &Path,
    mut envelope: PresetEnvelope,
    audio: Option<(Arc<Recording>, f64, f64)>,
) -> Result<(), String> {
    let store = notebook::store(dir);
    let path = store.new_path(0, Path::new(""), &envelope);
    if let Some((recording, from, to)) = audio {
        let file = path.with_extension("wav");
        bg_report::write_clip(&file, &recording, from, to).map_err(|e| format!("{e:#}"))?;
        let audio = EntryAudio {
            file: file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            offset: 0.0,
        };
        envelope.data["audio"] = serde_json::to_value(audio).map_err(|e| e.to_string())?;
    }
    preset::save(&path, &envelope).map_err(|e| e.to_string())
}
