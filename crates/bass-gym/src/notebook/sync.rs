//! The notebook's reading of the engine: whether its playback still runs.

use bg_audio::AudioEngine;

use super::model::Model;

/// Ends the notebook's playback once the engine's session has stopped.
pub fn sync(model: &mut Model, engine: &mut AudioEngine) {
    if model.playing.is_some() && !engine.session_running() {
        engine.release_replay();
        model.playing = None;
    }
}
