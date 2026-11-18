//! Real-time audio: device handling, the output mixer/scheduler, the input analysis
//! worker, and the session-logic interface exercises use to drive a practice session.

mod calibration;
mod clock;
mod config;
mod engine;
mod levels;
mod output;
mod recording;
mod replay;
mod session;
mod worker;

pub use calibration::{CALIBRATION_CLICKS, Calibration, CalibrationState};
pub use clock::Clock;
pub use config::{AnalysisConfig, AudioConfig, LOWPASS_OFF, QUIET_CUTOFF_RANGE, SoundConfig};
pub use engine::{AudioEngine, DeviceInfo, DeviceLists, EngineStatus};
pub use levels::{LevelBin, LevelTrack, TimedBin, slice as slice_levels};
pub use recording::{Gap, LoggedSound, Recorder, Recording, SessionId};
pub use replay::ReplayHandle;
pub use session::{SessionIo, SessionLogic, SessionState, Slot};
pub use worker::{InputMeter, TunerState};
