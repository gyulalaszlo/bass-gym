//! A made-up session for looking at the review without playing: a synthesized player
//! with timing errors, wrong notes, a missed note, stretches of eighths and uneven
//! dynamics, run offline through the real session logic. Set `BASS_GYM_FAKE_SESSION` to use it.

use std::f32::consts::TAU;

use bg_audio::{LevelTrack, Recorder, Recording, SessionIo, SessionLogic, SessionState, TimedBin};
use bg_core::SessionConfig;
use bg_core::music::midi_to_freq;
use bg_core::session::{AutoStop, Span, StopCondition, Trigger};
use bg_dsp::{LevelBinner, attack_level_db, levels::ATTACK_MS};

use bg_ui::views::beatgrid;

use crate::timing_session::{SharedTiming, TimingSession, lock};

const SR: f32 = 48_000.0;
const STEP: f64 = 0.01;
/// Timing errors in seconds, cycled through.
const ERRORS: [f64; 5] = [0.004, -0.02, 0.015, -0.006, 0.042];
const PITCHES: [i32; 6] = [28, 31, 35, 33, 40, 26];
/// How hard each note is played, cycled through (a different length from the others).
const GAINS: [f32; 7] = [1.0, 0.8, 1.1, 0.45, 0.9, 1.0, 0.7];

/// `BASS_GYM_FAKE_SESSION=grid` leaves the results closed, to show the beat grid.
pub fn opens_results() -> bool {
    std::env::var("BASS_GYM_FAKE_SESSION").as_deref() != Ok("grid")
}

/// `BASS_GYM_FAKE_SESSION=stats` opens the Statistics tab instead of Score + Audio.
pub fn opens_stats() -> bool {
    std::env::var("BASS_GYM_FAKE_SESSION").as_deref() == Ok("stats")
}

/// `base` shortened to a few bars, with a count-in.
pub fn config(base: &SessionConfig) -> SessionConfig {
    SessionConfig {
        count_in_bars: 1,
        auto_stop: AutoStop {
            enabled: true,
            when: StopCondition::Trigger(Trigger::After(Span::Bars(8))),
            ..Default::default()
        },
        ..base.clone()
    }
}

/// Adds a pluck at `gain` and returns its attack loudness.
fn pluck(audio: &mut Vec<f32>, start: f64, seconds: f64, freq: f32, gain: f32) -> f32 {
    let first = (start.max(0.0) * SR as f64) as usize;
    let len = (seconds * SR as f64) as usize;
    if audio.len() < first + len {
        audio.resize(first + len, 0.0);
    }
    for i in 0..len {
        let t = i as f32 / SR;
        let env = (t / 0.003).min(1.0) * (-t / 0.5).exp() * (1.0 - i as f32 / len as f32).sqrt();
        let tone: f32 = (1..5)
            .map(|h| (TAU * freq * h as f32 * t).sin() / h as f32)
            .sum();
        audio[first + i] += 0.3 * gain * env * tone;
    }
    let attack = ((ATTACK_MS / 1000.0 * SR) as usize).min(len);
    attack_level_db(&audio[first..first + attack], SR)
}

/// The level bins of `audio`, which starts at transport time 0.
fn levels(audio: &[f32]) -> LevelTrack {
    let mut binner = LevelBinner::new(SR);
    let mut track = LevelTrack::default();
    bin_into(&mut binner, audio, &mut track);
    track
}

/// Feeds `audio` (the samples after those already fed) to `binner`, adding its bins.
fn bin_into(binner: &mut LevelBinner, audio: &[f32], track: &mut LevelTrack) {
    let mut bins = Vec::new();
    binner.process(audio, &mut bins);
    for bin in bins {
        track.push(TimedBin {
            time: bin.start as f64 / SR as f64,
            bin,
        });
    }
}

/// Plays the session to its end and returns the recording.
pub fn run(logic: &mut dyn SessionLogic, shared: &SharedTiming, a4: f32) -> Recording {
    let mut player = Player::start(logic, a4);
    player.advance_to(logic, shared, f64::INFINITY);
    player.finish(logic)
}

/// The made-up player, a step at a time: [`run`] in pieces, for the demo that plays
/// the session in real time (`BASS_GYM_DEMO`).
pub struct Player {
    a4: f32,
    now: f64,
    next: usize,
    sounding: Option<(f64, f32)>,
    running: bool,
    audio: Vec<f32>,
    sounds: Vec<bg_audio::LoggedSound>,
    /// The level bins of `audio` up to `binned` samples.
    binner: LevelBinner,
    binned: usize,
    track: LevelTrack,
}

impl Player {
    pub fn start(logic: &mut dyn SessionLogic, a4: f32) -> Self {
        let mut sounds = Vec::new();
        logic.start(&mut SessionIo::offline_logged(0.0, 0.0, &mut sounds));
        Self {
            a4,
            now: 0.0,
            next: 0,
            sounding: None,
            running: true,
            audio: Vec::new(),
            sounds,
            binner: LevelBinner::new(SR),
            binned: 0,
            track: LevelTrack::default(),
        }
    }

    /// Transport time, in seconds.
    pub fn now(&self) -> f64 {
        self.now
    }

    /// Whether the session still runs (it stops itself, or after two minutes).
    pub fn running(&self) -> bool {
        self.running
    }

    /// Plays until transport time `until` or the end of the session.
    pub fn advance_to(&mut self, logic: &mut dyn SessionLogic, shared: &SharedTiming, until: f64) {
        while self.running && self.now < until {
            self.step(logic, shared);
        }
    }

    fn step(&mut self, logic: &mut dyn SessionLogic, shared: &SharedTiming) {
        let Self {
            a4,
            now,
            next,
            sounding,
            running,
            audio,
            sounds,
            ..
        } = self;
        let (now, a4) = (*now, *a4);
        if logic.tick(&mut SessionIo::offline_logged(now, 0.0, sounds)) != SessionState::Running
            || now >= 120.0
        {
            *running = false;
            return;
        }
        if let Some((end, freq)) = *sounding
            && now >= end
        {
            logic.note_off(end, -12.0, Some(freq));
            *sounding = None;
        }
        let target = lock(shared)
            .matcher
            .expected
            .get(*next)
            .map(|e| (e.time, e.len));
        if let Some((time, len)) = target {
            let at = time + ERRORS[*next % ERRORS.len()];
            if now >= at {
                let n = *next;
                *next += 1;
                // Some bars get eighths, whatever the groove asks for.
                let eighths = (4..8).contains(&(n % 12));
                if n % 11 != 7 {
                    let freq = midi_to_freq(PITCHES[n % PITCHES.len()] as f32, a4);
                    let held = len * if eighths { 0.42 } else { 0.9 };
                    logic.note_on(at, -12.0);
                    logic.note_pitch(at, freq);
                    let gain = GAINS[n % GAINS.len()];
                    let level = pluck(audio, at, held + 0.03, freq, gain);
                    logic.note_level(at, level);
                    if eighths {
                        logic.note_off(at + held, -12.0, Some(freq));
                    } else {
                        *sounding = Some((at + held, freq));
                    }
                }
                if eighths {
                    let freq = midi_to_freq(PITCHES[(n + 2) % PITCHES.len()] as f32, a4);
                    let (at, held) = (time + len * 0.5 + 0.008, len * 0.42);
                    logic.note_on(at, -12.0);
                    logic.note_pitch(at, freq);
                    let gain = GAINS[(n + 3) % GAINS.len()] * 0.8;
                    let level = pluck(audio, at, held + 0.03, freq, gain);
                    logic.note_level(at, level);
                    logic.note_off(at + held, -12.0, Some(freq));
                }
            }
        }
        self.now += STEP;
    }

    /// The input's level bins in `from..to`, as far as the player has got. Plucks only
    /// ever add sound from their onset on, so the audio before `now` is final.
    pub fn levels(&mut self, from: f64, to: f64) -> Vec<TimedBin> {
        let done = ((self.now * SR as f64) as usize).min(self.audio.len());
        if done > self.binned {
            let audio = &self.audio[self.binned..done];
            bin_into(&mut self.binner, audio, &mut self.track);
            self.binned = done;
        }
        self.track.slice(from, to).to_vec()
    }

    /// Stops the session and returns its recording.
    pub fn finish(mut self, logic: &mut dyn SessionLogic) -> Recording {
        let now = self.now;
        logic.stop(&mut SessionIo::offline_logged(now, 0.0, &mut self.sounds));
        let mut audio = self.audio;
        let mut recorder = Recorder::new(usize::MAX);
        audio.resize((now * SR as f64) as usize, 0.0);
        for (i, chunk) in audio.chunks(512).enumerate() {
            let time = i as f64 * 512.0 / SR as f64;
            recorder.feed(chunk, SR, 0, Some(time));
        }
        recorder.sounds_mut().extend(self.sounds);
        let mut rec = recorder.finish(now, 0.0);
        rec.levels = levels(&audio);
        rec
    }
}

/// `BASS_GYM_DEMO=results` opens the results once the demo has played.
pub fn demo_opens_results() -> bool {
    std::env::var("BASS_GYM_DEMO").as_deref() == Ok("results")
}

/// What the exercise's `sync` reads from a running demo instead of the engine.
pub struct DemoFrame {
    pub now: f64,
    pub running: bool,
    /// The input's level bins behind `now`, over the beat grid's span.
    pub levels: Vec<TimedBin>,
}

/// The made-up session played in real time, silently: the shell's demo clock drives
/// it (`ExerciseCtx::demo_time`), so the beat grid fills in as if someone played.
pub struct Demo {
    logic: TimingSession,
    shared: SharedTiming,
    player: Player,
}

impl Demo {
    pub fn start(mut logic: TimingSession, shared: SharedTiming, a4: f32) -> Self {
        let player = Player::start(&mut logic, a4);
        Self {
            logic,
            shared,
            player,
        }
    }

    /// Plays to transport time `t`; `behind` and `zoom` are the beat grid's.
    pub fn advance(&mut self, t: f64, behind: f64, zoom: f64) -> DemoFrame {
        self.player.advance_to(&mut self.logic, &self.shared, t);
        let now = self.player.now();
        let (t0, _) = beatgrid::span(&lock(&self.shared).bars, now, behind, 0.0, zoom);
        DemoFrame {
            now,
            running: self.player.running(),
            levels: self.player.levels(t0, now + 0.05),
        }
    }

    /// Ends the session and returns its recording.
    pub fn finish(mut self) -> Recording {
        self.player.finish(&mut self.logic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bg_core::ScoringThresholds;
    use std::sync::{Arc, Mutex};

    /// Played in small steps, the demo scores what the offline run does.
    #[test]
    fn stepped_matches_run() {
        let cfg = config(&SessionConfig::default());
        let session = |shared: &SharedTiming| {
            TimingSession::new(cfg.clone(), ScoringThresholds::default(), shared.clone())
        };
        let whole: SharedTiming = Arc::new(Mutex::new(Default::default()));
        let rec = run(&mut session(&whole), &whole, 440.0);

        let stepped: SharedTiming = Arc::new(Mutex::new(Default::default()));
        let mut demo = Demo::start(session(&stepped), stepped.clone(), 440.0);
        let mut t = 0.0;
        let mut bins = 0;
        while demo.advance(t, 1.0, 1.0).running {
            bins = bins.max(demo.player.track.bins().len());
            t += 1.0 / 15.0;
        }
        let demo_rec = demo.finish();
        assert!(bins > 0, "no live levels");
        let (a, b) = (lock(&whole), lock(&stepped));
        assert_eq!(format!("{:?}", a.matcher), format!("{:?}", b.matcher));
        assert_eq!(rec.levels.bins().len(), demo_rec.levels.bins().len());
    }
}
