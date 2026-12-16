# Architecture notes

Working notes on how the code fits together, kept so nobody has to re-read the whole
codebase to get started. Read these first, then open only the files you need.

References use `file.rs::symbol` rather than line numbers, so they survive edits. If a
doc disagrees with the code, the code wins: fix the doc in the same commit.

| Doc | Covers | Last verified at |
|---|---|---|
| [audio.md](audio.md) | Threads, rings, capture, mix, clock, latency, session lifecycle, scheduling, note detection | `e0091e1` |
| [ui.md](ui.md) | App shell, widget conventions, theme, beatgrid, results dialog, settings, presets | `e0091e1` |
| [ui-components.md](ui-components.md) | Component kit: tiers, Props / State / Msg / Emission, file layout, themes, testing, migration status | `(new)` |
| [data-model.md](data-model.md) | Plans, scoring, chords, what survives a session, time bases | `e0091e1` |

Update the "last verified" commit when you re-check a doc against the code, not on
every edit.

## Crates

Dependencies point one way:
`bg-core` / `bg-dsp` -> `bg-sound` -> `bg-audio` -> `bg-report` -> `bg-ui` -> `bg-exercises`
-> `bass-gym`, with `bg-layout` (the layout DSL) under `bg-ui`.

| Crate | Role | Depends on |
|---|---|---|
| `bg-core` | Music time, grooves, `SessionConfig`, `Planner`, `Matcher`, harmony, presets. No audio. | none |
| `bg-dsp` | Pitch tracker, `detect()`, `NoteDetector`, biquads | serde only |
| `bg-sound` | `Voice` / `SoundSource` registry, synth voices, SF2 through `rustysynth` | bg-core |
| `bg-audio` | cpal streams, `Clock`, output scheduler, analysis worker, `SessionLogic`, calibration | bg-core, bg-dsp, bg-sound, cpal, rtrb |
| `bg-report` | Bug reports: WAV, JSON, MIDI and zip of a recording's region | bg-core, bg-audio, bg-sound |
| `bg-layout` | The layout DSL: XML layout trees, their solver, hot reload, and the build-script code generator | egui, quick-xml |
| `bg-ui` | Themes, the component kit, `ExerciseType` / `PreferencePage` traits, `SettingsStore`, views and widgets | bg-core, bg-audio, bg-report, bg-layout |
| `bg-exercises` | Basic timing, Basic scales, Basic chords, Notebook practice, `TimingSession`, `Accompaniment`, the shared accompaniment module | bg-core, bg-dsp, bg-audio, bg-sound, bg-ui |
| `bass-gym` | App shell, the notebook screen, preference pages, directories | all of the above |
| `sf2pack` | FLAC to SF2 packing tool | standalone (dev-dep of bg-sound) |
| `icongen` | Renders `assets/icon/*.svg` into `AppIcon.icns` and `icon-256.png` | standalone (resvg, macOS `iconutil`) |

What this means in practice:
- Widgets in `bg-ui` can name `Chord`, `Scale`, `Matcher` and `BarPlan` (bg-core), but
  not `ChordSpan`, `ChordShared` or `PianoNote` (bg-exercises).
- `bg-audio` can't name exercise types either. `Slot` is in `bg-audio`, `SoundEvent` is
  in `bg-sound`.

## Commands

- Run: `cargo run -p bass-gym --release`
- Test: `cargo test --workspace`
- Format: `cargo fmt` (edition 2024 `rustfmt.toml`; a pre-commit hook lives in
  `.githooks/`)
- Build soundfonts: `cargo soundfonts` (`assets/soundfonts/*.sf2` is git-ignored)
- Render the app icon: `cargo icon` (after editing `assets/icon/icon.svg`, or
  `icon-small.svg`, the simplified drawing used at 16 and 32 px). The outputs are
  committed; `main.rs::icon` embeds `icon-256.png` as the window / Dock icon.
- README screenshots and GIFs: `scripts/readme-media.sh` (needs ffmpeg) rewrites
  `docs/media/` from the fake session and the demo. Rerun it after visible UI changes.

## Packaging (macOS)

- `scripts/bundle-macos.sh [--universal] [--dmg]` builds `target/bundle/Bass Gym.app`
  (and `Bass-Gym-<version>.dmg`); `scripts/install-macos.sh [--no-build]` copies it
  into `~/Applications`.
- Bundle layout: `Contents/MacOS/bass-gym`, `Contents/Resources/AppIcon.icns`,
  `Contents/Resources/soundfonts/*.sf2` (found by `soundfonts.rs::dirs` through
  `../Resources/soundfonts`), and `Info.plist` from `packaging/macos/Info.plist` with
  the workspace version filled in. Fonts and layout XML are compiled in, so the
  SoundFonts are the only runtime files.
- `NSMicrophoneUsageDescription` must stay in the plist: without it macOS refuses the
  input stream of a bundled app.
- Signed ad hoc unless `CODESIGN_IDENTITY` is set (then hardened runtime plus
  `packaging/macos/entitlements.plist`, which grants audio input). An ad-hoc signature
  changes with every build, so macOS may ask for the microphone again after a reinstall.
- Only the display name is "Bass Gym": the binary, the eframe app id and the config
  dir (`ProjectDirs` "bass-gym") keep the old name, so settings carry over.

## Debug environment variables

Handled in `bass-gym/src/app/` (`mod.rs`, `screenshot.rs`) and `main.rs`:

| Variable | Effect |
|---|---|
| `BASS_GYM_SCREENSHOT=<file.ppm>` | Saves the window after 2 s and quits |
| `BASS_GYM_SIZE=<w>x<h>` | Fixed window size |
| `BASS_GYM_EXERCISE=<id>` | Exercise shown (`basic_timing`, `basic_scales`, `diatonic_chords`, `notebook_practice`) |
| `BASS_GYM_NOTEBOOK=1` | Opens the notebook screen at start |
| `BASS_GYM_PREFS=<page id>` | Opens a preferences page (drawn in the main window in screenshot mode) |
| `BASS_GYM_FAKE_SESSION=1` | Runs `bg-exercises/src/fake_session.rs` and opens the Score + Audio tab; `=editor` opens the marker editor too, `=stats` the Statistics tab, `=grid` leaves the results closed to show the beat grid |
| `BASS_GYM_DEMO=1` | Plays the same fake session in real time, silently, through the live beat grid (Basic timing, scales and chords); `=results` opens the results when it ends |
| `BASS_GYM_RECORD=<dir>` | Saves `frame-00001.png`... every frame (after 1 s) and quits; `BASS_GYM_RECORD_SECONDS` (10) and `BASS_GYM_RECORD_FPS` (15). The demo then advances one frame step per saved frame |

For screenshots, set `HOME` to a scratch folder so the real settings and presets stay
untouched: the fake session changes the exercise's session settings.

## Conventions

- `//!` module docs, short comments, British spelling ("colour").
- Additive config changes need only `#[serde(default)]`. Preset restructures need a
  `current_version` bump plus `migrate_step`.
- Keep logic in pure functions outside painters, because that's what's easiest to test.
  Interaction can be tested too, with `kit::Rig` (see `ui-components.md`).
- Tests: `#[cfg(test)]` modules, plus offline end-to-end tests in
  `crates/bg-exercises/tests/` (`pipeline.rs`, `basic_chords.rs`, `basic_scales.rs`). These synthesise a
  `pluck`, run it through `NoteDetector` and `TimingSession` using `SessionIo::offline`,
  and assert on `Matcher`. They re-implement the worker loop; `worker.rs` and
  `clock.rs` have no tests of their own.
- `samples/e-piano/` holds LFS FLACs for `sf2pack`. Nothing else reads `samples/`.
- This is a solo repo: commit straight to main. Stage files by name, because large
  untracked sample folders may be sitting in the tree.
