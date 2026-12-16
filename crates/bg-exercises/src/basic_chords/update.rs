//! How Basic chords' model changes. Pure: no egui and no engine.

use bg_ui::kit::{Component, Emit};
use bg_ui::views::results::ResultsTab;
use bg_ui::views::review::{self, Review};
use bg_ui::views::tap_tempo::{self, TapTempo};

use super::data::{BasicChordsData, resolve_progression};
use super::effects::{Effect, Start};
use super::model::{Kind, Model};
use super::msg::Msg;
use super::view::config::{piano, progression, scoring};

/// What a session started now would be, or why it can't start.
pub fn start(m: &Model) -> Result<Start, String> {
    let seed = if m.data.new_seed_each_start {
        m.frame.wall_seed
    } else {
        m.data.seed
    };
    let notebook = if m.kind == Kind::Notebook {
        Some(
            m.notebook
                .as_ref()
                .map(|(entry, _)| entry.clone())
                .ok_or_else(|| {
                    "the notebook entry was deleted or moved out of the notebook".to_owned()
                })?,
        )
    } else {
        None
    };
    let progression = if notebook.is_some() {
        Vec::new()
    } else {
        resolve_progression(&m.data, seed)?
    };
    Ok(Start {
        data: m.data.clone(),
        progression,
        seed,
        a4: m.frame.a4,
        grade_mode: m.frame.grade_mode,
        scoring: m.frame.scoring.clone(),
        timing: m.timing.clone(),
        chords: m.chords.clone(),
        targets: m.targets.clone(),
        notebook,
        max_recording_bytes: m.frame.max_recording_bytes,
    })
}

/// Applies a settings change. A real change drops the results.
fn edit(m: &mut Model, f: impl FnOnce(&mut BasicChordsData)) {
    let before = m.data.clone();
    f(&mut m.data);
    if m.data != before {
        m.has_results = false;
        m.run_seed = None;
    }
}

pub fn update(m: &mut Model, msg: Msg, fx: &mut Emit<Effect>) {
    match msg {
        Msg::Frame(f) => {
            // The session just ended: show its results.
            if m.frame.running && !f.running && m.has_results {
                m.show_results = true;
            }
            m.frame = f;
            // Results are gone (config changed): free the recording and the review.
            if !m.has_results {
                m.capture.clear();
                m.review = None;
            }
        }
        Msg::Entry(id) => {
            if m.kind == Kind::Notebook {
                edit(m, |d| {
                    d.notebook.get_or_insert_default().entry = Some(id);
                });
                m.pending_entry_defaults = true;
                m.loaded_entry = None;
                m.notebook = None;
                m.notebook_path = None;
                m.notebook_modified = None;
                m.notebook_error = None;
            }
        }
        Msg::ScorePitch(on) => edit(m, |d| {
            d.notebook.get_or_insert_default().score_pitch = on;
        }),
        Msg::EntryLoaded(result) => {
            let id = m.data.notebook.as_ref().and_then(|s| s.entry);
            m.loaded_entry = id;
            match result {
                Ok(loaded) => {
                    if m.pending_entry_defaults {
                        m.data.session.tempo = loaded.data.tempo;
                        m.data.session.time_sig = loaded.data.sig;
                        m.data.session.key = loaded.data.key;
                        m.pending_entry_defaults = false;
                    }
                    m.notebook = Some((loaded.data, loaded.name));
                    m.notebook_path = Some(loaded.path);
                    m.notebook_modified = Some(loaded.modified);
                    m.notebook_error = None;
                }
                Err(e) => {
                    m.notebook = None;
                    m.notebook_path = None;
                    m.notebook_modified = None;
                    m.notebook_error = Some(e);
                }
            }
        }
        Msg::Recorded(r) => {
            if m.has_results {
                m.capture.set(r);
            }
        }
        Msg::ReviewReady(input) => {
            if m.has_results && m.review.is_none() {
                m.review = Some(Review::new(*input));
            }
        }
        Msg::Review(msg) => {
            if let Some(r) = m.review.as_mut() {
                let mut review_fx = Emit::new();
                review::update(r, msg, &mut review_fx);
                fx.extend_map(review_fx, Effect::Review);
            }
        }
        Msg::Transport => {
            if m.frame.running {
                fx.send(Effect::Stop);
            } else if m.frame.clock_running {
                match start(m) {
                    Ok(s) => {
                        m.error = None;
                        fx.send(Effect::Start(Box::new(s)));
                    }
                    Err(e) => m.error = Some(format!("Can't start: {e}")),
                }
            }
        }
        Msg::Started { id, seed } => {
            m.capture.begin(id);
            m.review = None;
            m.results_tab = ResultsTab::Stats;
            m.has_results = true;
            m.show_results = false;
            m.run_seed = Some(seed);
        }
        Msg::OpenResults => {
            if m.has_results && !m.frame.running {
                m.show_results = true;
            }
        }
        Msg::Session(cfg) => edit(m, |d| d.session = *cfg),
        Msg::Tap(msg) => {
            let mut out = Emit::new();
            TapTempo::update(&mut m.tap, &(), msg, &mut out);
            for tap_tempo::Emission::Tempo(bpm) in out {
                edit(m, |d| d.session.tempo = bpm);
            }
        }
        Msg::Progression(e) => edit(m, |d| match e {
            progression::Emission::Progression(p) => d.progression = p,
            progression::Emission::ChordLength(l) => d.chord_length = l,
            progression::Emission::Seed(s) => d.seed = s,
            progression::Emission::NewSeedEachStart(b) => d.new_seed_each_start = b,
            progression::Emission::KeepRunSeed(s) => {
                d.seed = s;
                d.new_seed_each_start = false;
            }
        }),
        Msg::Piano(e) => edit(m, |d| match e {
            piano::Emission::Comp(c) => d.piano.comp = c,
            piano::Emission::Jazziness(v) => d.piano.jazziness = v,
            piano::Emission::Width(v) => d.piano.width = v,
            piano::Emission::CenterOctave(o) => d.piano.center_octave = o,
            piano::Emission::Humanize(v) => d.piano.humanize = v,
            piano::Emission::PianoVolume(v) => d.piano.piano_volume = v,
            piano::Emission::Velocity(v) => d.piano.velocity = v,
            piano::Emission::PlayTargets(on) => d.piano.play_targets = on,
            piano::Emission::TargetVelocity(v) => d.piano.target_velocity = v,
            piano::Emission::Release(v) => d.piano.release = v,
            piano::Emission::Keyboard(k) => d.keyboard = k,
        }),
        Msg::Scoring(e) => edit(m, |d| match e {
            scoring::Emission::Scoring(s) => d.scoring = s,
            scoring::Emission::Checker(c) => d.checker = c,
        }),
        Msg::ResultsOpen(open) => m.show_results = open && m.has_results,
        Msg::ResultsTab(tab) => m.results_tab = tab,
        Msg::Load(data) => {
            m.data = *data;
            m.has_results = false;
            m.run_seed = None;
        }
        Msg::FakeSession {
            recording,
            open_results,
            open_stats,
            seed,
        } => {
            m.capture.set(recording);
            m.has_results = true;
            m.show_results = open_results;
            m.results_tab = if open_stats {
                ResultsTab::Stats
            } else {
                ResultsTab::Review
            };
            m.run_seed = Some(seed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::basic_chords::data::{FixedSource, ProgressionKind};
    use crate::basic_chords::model::Frame;
    use crate::basic_chords::msg::LoadedEntry;
    use bg_audio::SessionId;
    use bg_core::notebook::EntryData;

    fn send(m: &mut Model, msg: Msg) -> Vec<Effect> {
        let mut fx = Emit::new();
        update(m, msg, &mut fx);
        fx.into_vec()
    }

    fn ready() -> Model {
        let mut m = Model::default();
        send(
            &mut m,
            Msg::Frame(Frame {
                clock_running: true,
                wall_seed: 99,
                ..Frame::default()
            }),
        );
        m
    }

    #[test]
    fn starts_with_the_preset_seed_or_a_new_one() {
        let mut m = ready();
        m.data.seed = 7;
        let Ok(s) = start(&m) else { panic!() };
        assert_eq!(s.seed, 7);
        m.data.new_seed_each_start = true;
        let Ok(s) = start(&m) else { panic!() };
        assert_eq!(s.seed, 99);
    }

    #[test]
    fn a_bad_progression_reports_instead_of_starting() {
        let mut m = ready();
        m.data.progression.kind = ProgressionKind::Fixed;
        m.data.progression.source = FixedSource::Custom;
        m.data.progression.custom = "not numerals".into();
        assert!(send(&mut m, Msg::Transport).is_empty());
        assert!(
            m.error
                .as_deref()
                .is_some_and(|e| e.starts_with("Can't start"))
        );
        m.data.progression.custom = "I IV V".into();
        assert!(matches!(
            send(&mut m, Msg::Transport).as_slice(),
            [Effect::Start(_)]
        ));
        assert_eq!(m.error, None);
    }

    #[test]
    fn edits_drop_the_results_and_the_run_seed() {
        let mut m = ready();
        send(
            &mut m,
            Msg::Started {
                id: SessionId::UNUSED,
                seed: 5,
            },
        );
        assert_eq!(m.run_seed, Some(5));
        let same = m.data.piano.jazziness;
        send(&mut m, Msg::Piano(piano::Emission::Jazziness(same)));
        assert!(m.has_results, "no change, nothing dropped");
        send(&mut m, Msg::Piano(piano::Emission::Jazziness(0.9)));
        assert!(!m.has_results);
        assert_eq!(m.run_seed, None);
    }

    fn loaded(data: EntryData) -> LoadedEntry {
        LoadedEntry {
            data,
            name: "Idea".into(),
            path: std::path::PathBuf::from("idea.json"),
            modified: std::time::SystemTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn entry_loaded_copies_tempo_sig_and_key_once() {
        use bg_core::TimeSignature;
        use bg_core::harmony::{Mode, Scale};
        let mut m = ready();
        m.kind = Kind::Notebook;
        m.data.notebook = Some(super::super::data::NotebookSettings {
            entry: Some(uuid::Uuid::new_v4()),
            ..Default::default()
        });
        m.pending_entry_defaults = true;
        let key = Scale {
            root: 7,
            mode: Mode::Dorian,
        };
        let entry = EntryData {
            tempo: 77.0,
            sig: TimeSignature { num: 3, den: 4 },
            key,
            ..Default::default()
        };
        send(&mut m, Msg::EntryLoaded(Ok(loaded(entry.clone()))));
        assert_eq!(m.data.session.tempo, 77.0);
        assert_eq!(m.data.session.time_sig, TimeSignature { num: 3, den: 4 });
        assert_eq!(m.data.session.key, key);
        assert!(!m.pending_entry_defaults);
        assert_eq!(m.notebook_path, Some(std::path::PathBuf::from("idea.json")));
        // A later load doesn't overwrite the user's tempo and key.
        send(
            &mut m,
            Msg::EntryLoaded(Ok(loaded(EntryData {
                tempo: 100.0,
                ..entry
            }))),
        );
        assert_eq!(m.data.session.tempo, 77.0);
    }

    #[test]
    fn a_failed_entry_load_is_not_retried_every_frame() {
        let mut m = ready();
        m.kind = Kind::Notebook;
        let id = uuid::Uuid::new_v4();
        m.data.notebook = Some(super::super::data::NotebookSettings {
            entry: Some(id),
            ..Default::default()
        });
        m.loaded_entry = None;
        send(&mut m, Msg::EntryLoaded(Err("gone".into())));
        assert_eq!(m.loaded_entry, Some(id));
        assert_eq!(
            m.loaded_entry,
            m.data.notebook.as_ref().and_then(|s| s.entry)
        );
        assert!(m.notebook_path.is_none());
    }

    #[test]
    fn keeping_the_run_seed_turns_off_new_seeds() {
        let mut m = ready();
        m.data.new_seed_each_start = true;
        send(
            &mut m,
            Msg::Progression(progression::Emission::KeepRunSeed(42)),
        );
        assert_eq!((m.data.seed, m.data.new_seed_each_start), (42, false));
    }
}
