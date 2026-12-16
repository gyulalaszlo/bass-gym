# UI

egui and eframe 0.36 with the `glow` backend, plus `egui-phosphor` icons (re-exported as
`bg_ui::icons`). `bg-ui` re-exports `egui`. `egui_plot` and `egui_extras` aren't used.

## App shell (`crates/bass-gym/src/app/`)

- `eframe::App::ui` draws the sidebar and a central panel with the tuner, preset bar,
  toolbar and a vertical ScrollArea. `exercise.et.ui(ui, &mut ectx)` runs inside that
  ScrollArea.
- The shell is the root of the kit tree. The sidebar (`sidebar.rs`), the preset bar
  (`presets/bar.rs`, a component; `presets::run` does its operations on the store) and
  the preferences page list (`prefs.rs`) send `Msg`s, and `BassGymApp::update` carries
  them out. `state.rs` is what survives a restart, and `theme.rs` the shell's theme root.
- Preferences open in a separate viewport.
- Presets (`presets/`): `PresetStore` (`bg-core/src/preset.rs`) scans a list of preset
  dirs recursively. Each `<uuid>.json` belongs to the exercise named in its envelope, and
  its folder is just where it sits, so a downloaded folder can be dropped into any dir.
  `roots[0]` is the user's own `<config dir>/presets`, and the rest come from the Presets
  page (`pages/presets.rs`, settings id `presets`). The page asks the app to rescan
  through a shared `Rc<presets::Rescan>`, because `PrefsCtx` can't reach the store. The
  app writes back the preset and folder counts it found, and the page shows them.
- The preset bar has a column folder browser (`bg-ui/src/views/folder_browser.rs`, a view in a
  `dropdown_panel` that stays open while you click through it) and a preset dropdown for
  the selected folder. `ExerciseSlot.folder` is the selected folder: loading a preset
  selects its folder, and New saves into it. Edit changes the name, description and tags
  in the envelope, and lists `ExerciseSlot::changes` (`preset::diff` of the baseline
  against the working data). It doesn't save the settings themselves.
- `persist_egui_memory` is false.
- The **notebook** (`bass-gym/src/notebook/`, a tier-3 program owned by the shell) is a
  separate screen, not an exercise. The sidebar's bottom section toggles it (disabled
  while a session runs; `BASS_GYM_NOTEBOOK=1` opens it at start), and while it's open the
  central panel shows it instead of the preset bar, toolbar and exercise; the tuner
  stays. It keeps a `PresetStore` on `<data dir>/notebook`, a folder selection, the
  selected entry's envelope and working `EntryData`, cached 2-bar previews, and the
  editor's state. Edits and metadata changes save the entry (with its `.wav`) on every
  change; a rescan follows each store operation. "Practice" closes it and opens Notebook
  practice on that entry.
- The review's Score + Audio tab has **Add to notebook** with a **with audio** toggle
  when `ReviewInput.notebook` is set. It captures the selected bars and writes
  `<uuid>.json` (and, with audio, `<uuid>.wav` from the selected range) into the notebook
  root. The result is shown next to the button.
- Basic chords has a second Kind, **Notebook practice** (`notebook_practice`): the entry's
  notes are the targets (mapped to the practice key, played with the tempo from the
  session), its chords drive the shared Piano accompaniment, and the usual toolbar
  tempo / key and Piano menu apply. The toolbar's progression slot holds an Entry menu
  (pick an entry, Score pitch) instead of the progression menu. Picking an entry
  or practising from the notebook records the id; the next `sync` loads the entry and
  copies its tempo, signature and key once. While no session runs, `sync` compares the
  entry file's mtime with the loaded one, so edits made in the notebook are used by the
  next start; a failed load records the attempted id and isn't retried every frame.

## How state reaches widgets

```rust
pub struct ExerciseCtx<'a> {
    pub engine: &'a mut AudioEngine,
    pub settings: &'a mut SettingsStore,
    pub scoring: &'a ScoringThresholds,
    pub data_dir: Option<&'a Path>,
    pub demo_time: Option<f64>,   // BASS_GYM_DEMO only
}
```

- Demo (`BASS_GYM_DEMO`): the shell calls `ExerciseType::debug_demo` once, which keeps
  a `fake_session::Demo` (the fake session as a stepping `Player`) on the exercise and
  sends `Started(SessionId::UNUSED)`. Each frame the exercise's `demo()` (in `mod.rs`,
  after `sync`) advances it to `demo_time` and overwrites `Frame.running`, `clock_now`
  and `levels`, so the live grid plays with no engine session and no sound. When it
  ends, it sends the usual `FakeSession` message. `demo_time` is wall time, or one step
  per saved frame while `BASS_GYM_RECORD` runs.

- Each `ExerciseType` (`bg-ui/src/exercise.rs`) owns an `Arc<Mutex<TimingShared>>`. The
  worker writes it and the UI locks it per frame.
- Widgets are stateless: they get borrowed data, and mutable view state arrives as
  `&mut` (for example `zoom: &mut usize`).
- Persistent view settings go through `SettingsStore` under an id, as `ViewPrefs` does
  (`bg-ui/src/view.rs`).
- Transient widget state uses `ctx.data` temp storage.

## Painter conventions

New and migrated UI code uses the component kit: see
[ui-components.md](ui-components.md). The conventions below are for the widgets that
aren't migrated yet.

Widgets live one per module in `bg-ui/src/widgets/`, each with a `pub mod` line in
`widgets/mod.rs`.

1. A free fn (`theme::section`), or
   painting into a given rect via `views/performance.rs::Indicator`.
2. `ui.allocate_exact_size(...)`, then `ui.painter_at(rect)`, which clips to the rect.
3. Local `x_of` / `y_of` closures for mapping.
4. All colours from `theme::*`, tinted with `.gamma_multiply(a)`. Upper-case mono labels.
5. Hover details through `resp.on_hover_ui_at_pointer`.
6. Child buttons use `ui.new_child(UiBuilder::new().max_rect(..))`, because `Ui::put`
   moves the cursor back.
7. Most interaction is click only (`views/groove_editor.rs`). `views/marker_editor/` shows
   drag gestures.
8. `is_rect_visible` culling appears in `views/performance.rs` and the review rows.

`button.rs::selectable` and `selectable_value` work as tab-like primitives. Both take a
`button::Theme` through `.theme(&t)`. `.color(c)` is short for
`.theme(&Theme::colored(.., c))`. The
preferences page list uses them; `.centred()` centres the text.

The toolbar's arrangement is `widgets/toolbar.layout.xml`. Each item runs in its slot
through `Toolbar::at(Item::Tempo, |tb| ..)`, and its width is measured for the next
frame's layout. Menu open-state ids hang off the toolbar's root id, so the chips and the
practice menu (in different slots) share one.

Toolbar menus (`toolbar.rs`): `menu` is an icon button opening a tabbed panel, and
`menu_labelled` the same with the current value as its label, optionally at a fixed
width (cut short with "…") so a changing label doesn't move later items. Time signature
and key use the latter, with `choice_grid` (equal-width, centred selectables).

Two slots belong to the exercise and hide when it doesn't fill them, like the chips:
`progression` (next to the key) and `piano` (between the key and the practice options).
Basic chords puts its Progression menu (labelled with the numerals,
`props.rs::progression_label`) and Piano menu (Comping / Sound / Display, including
`KeyboardOptions.visible`) there, so its settings area keeps only Scoring and the
groove panel. Notebook practice puts its Entry menu (entry list, Score pitch) and the
same Piano menu there, and hides the settings area. Its Piano menu also shows Play target
notes / Target velocity, since that Kind has pitched targets; Basic chords does not. The
Piano menu's Sound block has a Velocity slider that scales every comp hit. More settings
will move to the toolbar the same way.

The toolbar's look is a `toolbar::Theme` the shell passes to `show_toolbar`; building
blocks read it through `Toolbar::theme`. Tap tempo isn't one of them: each exercise
keeps a `tap_tempo::State` in its model, shows `TapTempo::view` in its toolbar region
and routes `Msg::Tap` to `TapTempo::update`.

Shortcuts: Space starts / stops (`Toolbar::transport`) and plays / stops the review;
M toggles monitoring (`app/sidebar.rs`). Both are ignored while a text field has
the keyboard.

## Theme (`bg-ui/src/theme.rs`)

The style is ECAM (Airbus cockpit display). Colour is reserved for meaning: green
normal, cyan selectable / units, amber caution, red fault, magenta targets.

- `Palette`: `bg, panel, raised, line, grid, dim, text, green, amber, red, cyan,
  magenta, button_base`. Backed by a global `RwLock<Palette>`.
- `Tokens` (`theme::tokens()`) holds the palette plus text scale, button rounding and
  tint. Component themes are built from it (see [ui-components.md](ui-components.md)).
  Code that isn't migrated reads the free functions such as `theme::green()`, which
  read the same globals.
- `GradeColors` is the shared grade sub-theme.
- There are 5 presets. `Day` is light, so painters can't assume a black background.
- `theme::grade_color(Grade)` / `GradeColors::get`: Good green, Ok amber, Poor red,
  Missed red at 0.5.
- `mono(size)` and `prop(size)` apply the text scale. Helpers: `caption`, `section`,
  `responsive_columns`, `title_label`.
- Fonts are set in `theme::apply`, which is where any bundled font is registered.

## Beatgrid (`bg-ui/src/views/beatgrid/`)

A tier-1 kit view: `mod.rs` (props), `theme.rs`, `layout.rs` (pure, tested),
`beatgrid.layout.xml` (its rects, through the layout DSL: see
[ui-components.md](ui-components.md)) and `paint.rs`.

```rust
pub struct Props<'a> {
    pub now: f64, pub bars: &'a [BarPlan], pub matcher: &'a Matcher,
    pub steps_per_beat: u32, pub bars_behind: f64, pub bars_ahead: f64,
    pub chords: &'a [(f64, f64, String)], pub score: Option<LiveScore<'a>>,
    pub lane_height: f32, pub zoom: f64,
    pub wave: Option<LiveWave<'a>>,   // { bins: &[TimedBin], prefs: &WavePrefs }
}
```

- `kit::show::<Beatgrid>(ui, "grid", &props, &theme)`. The theme comes from a
  `ThemeCache<beatgrid::Theme>` on the exercise. The exercise sets the note lane's
  height (102 in Basic timing, 108 in Basic chords). The theme's `Metrics` add the
  header, chord band and footer, which grow with the text size, so the grid is 150 and
  180 tall at the default size.
- Zoom: `view.rs::ZOOM_STEPS = [0.5, 0.75, 1.0, 1.5, 2.0]`, default index 2, stored in
  `ViewPrefs.grid_zoom` and set in the Display preferences. The step divides the visible
  span.
- The mapping is linear in seconds, so a tempo change alters bar widths on screen.
`layout.rs::layout` gives the visible span `t0 = now - behind`, `t1 = now + ahead`
(`behind = bars_behind * bar_len / zoom`, and likewise ahead) and one `TimeAxis` over it,
shared by the grid and the score.

`score: Some(LiveScore)` adds a staff above the grid on the same axis, built each frame
from the bars in view with `until = now`. `LiveScore::layout` has a fixed range so the
grid doesn't jump. A sounding note appears once its pitch arrives.
`ViewPrefs.show_score` and `.score_size` set it, in the Display preferences. The
Results score has its own `.results_score_size`.

`wave` adds the input's spectral waveform (`widgets/spectral.rs`) in a strip above the
grid (below the score) or below it, `ViewPrefs.wave.position` and `.height`, through the
`wave_top` / `wave_bottom` slots; all of `WavePrefs` is set in the Display preferences'
Waveform section. It shows only if `prefs.show`. With `level_ticks` each note's
`level_db` is marked on it in the note's grade colour, across its attack. Hovering a
played note shows its relative level (`layout::note_at`, `level_text`). The exercises
fill `bins` through `live_wave.rs`: while running, `sync` copies the bins behind now
(`beatgrid::span`) with `engine.live_levels` into `Frame.levels`; afterwards they come
from `Recording.levels`; before a session there are none.

`bar_len` is the duration of the current bar. Nothing scrolls: everything repaints from
`now` with `x_now` fixed, and the exercise calls `request_repaint()` while running.
After a session `now = last_time(...)`, and before one a `preview()` is shown.

Draw order (`paint.rs`, one function per step):
1. The live score, if shown, and the waveform strip, if shown (background, waveform,
   loudness ticks, frame, now line). Then the grid's background and frame.
2. Per visible bar: count-in fill, bar number and BPM, "CLICK OFF" band if muted, solid
   bar line.
3. Dashed beat and sub-step lines. These are the grid, not expected notes.
4. Chord band, when `chords` isn't empty.
5. Expected notes as rectangles (height 20, or 30 if accented). Undecided: `text`
   outline, `cyan` while active. Decided: grade colour at 0.18 fill plus a stroke.
6. Played notes as brackets in their grade colour, with a timing-error line. Extra notes
   sit in a lane above, in red. In `Separate` mode a harmony dot appears above the note.
7. Magenta now line with a triangle.

Culling relies on time-sorted vectors.

## Bass neck (`bg-ui/src/views/neck.rs`)

A tier-1 view for Basic scales: strings (lowest at the bottom, as in tab) of a `Tuning`
(4 or 5 strings, in `ScaleSettings`), 12 frets, or 24 when the notes go past the top
string's 12th, spaced evenly (not to scale), the scale's pitch classes (`tones`) named
by the key's `Spelling::name` (so notes outside the key take its signature's signs: E
blues has an A#), roots green, the note to play magenta and the next one ringed.
The same targets go to the live score (`LiveScore.targets`) as magenta ghost noteheads
ahead of the playhead. Basic scales' Scale menu (`basic_scales/menu.rs`) sits in the toolbar's `progression`
slot: scale, span, start octave, step and tuning. `basic_scales::at` picks both from the targets at the grid's time. The same
targets fill the beat grid's chord band with note names, so the lane is 108 tall there.

## Score, waveform and marker editor

- `widgets/time_axis.rs::TimeAxis` maps time to x. Anything that must line up shares one.
- `widgets/score.rs::ScoreView` paints `bg_core::score` bars along a `TimeAxis` in a
  `score::Theme`'s colours, with
  `StaffLayout` for vertical sizes. Notation glyphs come from Bravura
  (`assets/fonts/`, SIL OFL), a separate `FontFamily::Name(MUSIC_FONT)` set up in
  `theme::apply`. `Draw::glyph` places glyphs by their baseline, since SMuFL fonts have
  extreme line metrics; font size is four staff spaces.
- `widgets/waveform.rs` paints any `PeakSource` with auto vertical zoom and an optional
  log scale. The marker editor uses it.
- `widgets/spectral.rs` paints `TimedBin`s on a fixed dB scale (`view.rs::DbScale`, from
  `WavePrefs.top_db` / `range_db`: 0 dBFS and 48 dB by default), never zoomed to fit, so
  a loudness has the same height all session. Per 1 pt column: the sample peak faint,
  the band RMS solid, coloured by the band shares times `WavePrefs.band_weights`
  (default 1 / 2 / 4, set in the Display preferences; low cyan, mid amber, high text:
  grade colours are left for the ticks). `WaveShape` is Mirrored or FromBaseline,
  with dB guides every 12 dB. `paint_ticks` marks notes' attack loudness on it.
- `views/marker_editor/` is a generic tier-2 component: it takes a `PeakSource`,
  read-only overlays, the owner's `Marker`s, a snap function and a `new_marker` factory,
  and holds no session types. `add_remove: false` fixes the marker set, for loop points.
  The owner keeps `EditorState` and the markers. The editor emits `Add` / `Move` /
  `Remove` / `Relabel`, which `apply` makes to a `Vec`. Its `update` needs no props, so
  the review (a sub-program) routes its messages through `review::Msg::Editor`.
- `input.rs` reads egui into a plain `Input`, and `interpret` (pure, tested) turns it into
  messages, following the gesture and selection within the frame (a drag can start and
  move in one). Keep `Response` calls outside `ui.input(..)`: both lock the context.
- Editor drags work like Ableton: `WaveView::navigate` keeps the point where the drag
  began under the pointer while vertical movement zooms (down zooms in). Labels wrap and
  grow, and the area under the waveform grows with the tallest one in view.
- `Header` draws something above the waveform on the same axis; the review uses it for
  the score. New markers and clicked labels take keyboard focus (`focus_label` asks for
  two frames, as the click can take focus away on its own frame).
- `ScoreView` paints chord marks first, then staff, then notes, so marks stay a hint.
- `Lead { clef, key, sig }` draws at the start of a review row (key on every row, clef
  on the first). The live score and the editor header have no lead; `paint_fixed_lead`
  covers their left end with the clef and key while notes scroll behind.

## Results dialog (`bg-ui/src/views/results/`)

- `results_dialog(ctx, open, title, add)` is an `egui::Modal` with a title, a vertical
  ScrollArea and a Close button. Width clamps to 320-960 pt.
- It closes on Close, Space, Esc or a click outside. The Space check runs after `add`,
  so content can consume Space first, as `SessionReview` does for play / stop.
- `modal_open` keeps the toolbar's Space-to-start from firing while it's open.
- `results_dialog(ctx, &theme.dialog, open, title, tab, add)` is the modal container.
  The `Stats` view (`results::Props { stats, thresholds, tables }`) draws summary
  groups, `accuracy_timeline` (`timeline.rs`), `dynamics_timeline` (`dynamics.rs`: each
  note's ± dB from the median over time, ±12 dB, a ±3 dB band, accents as rings), three
  `views::histogram`s, the grade and
  tempo tables, and an exercise-specific `tables` callback. `block(ui, theme, ..)`
  captions an exercise's table. All of it reads `results::Theme`.
- It's called from each exercise's `view/results.rs`. Basic chords' closure adds "Per
  chord" (`view/per_chord.rs`, rows computed in `props.rs::per_chord`). Its HIT and IN
  CHORD columns hide when the preset scores no targets or no chord fit.
- Passing a `ResultsTab` shows the tabs. Score + Audio widens the dialog to 1400 pt.
- While a text field or popup is active, Esc and clicks outside don't close the dialog.
- `results_button` reopens it. Any config edit or preset load clears `has_results`,
  after which results can't be reached.
- `matcher.stats()` is recomputed every frame while open.

## Session review (`bg-ui/src/views/review/`)

The Score + Audio tab, as a kit sub-program (see
[ui-components.md](ui-components.md)): the exercise keeps the `Review` in its model, so
selection, markers and playback survive closing the dialog. It's built from a
`ReviewInput` snapshot (`Msg::ReviewReady`, sent by the exercise's `sync::review` once
`!session_running` and the recording has arrived), and released with `has_results`.

The exercise routes it:
- wraps `review::Msg` in `Msg::Review` and calls `review::update`;
- wraps `review::Effect` in `Effect::Review` and calls `review::run`;
- calls `review::sync` before the dialog and sends `review::Msg::Tick` after it.

Files:
- `update.rs`: pure, with tests for playback, queueing and selection.
- `effects.rs`: replay start / stop / release, the replay options, the export thread and
  opening the folder.
- `sync.rs`: the clock while a replay runs, and polling the export.
- `view/`: controls, report row, score rows and the marker editor.
- `theme.rs`: every colour and size.

- Rows of whole bars: one shared `TimeAxis` per row for score and waveform. Staff
  spacing is `ViewPrefs.results_score_size`, passed in `review::Props` each frame, and
  `bars_per_row` scales with it.
- "Back to score" sets `reveal` to the editor view's centre; `rows` scrolls that row
  into view and sends `Revealed`. A short last row keeps the scale of full rows. Rows
  are culled with `is_rect_visible`.
- The rows' waveform is the spectral one on `Recording.levels`, with the beat grid's
  `WavePrefs` (`review::Props.wave`), and loudness ticks drawn over the note markers.
  A recording without levels falls back to the min/max painter (and the Log toggle).
- `overlays` draws string noise (`Matcher.noise`) as faint dotted spans on the waveform.
- Click the score to select a bar and play from there to the end of the session: from
  the recorded note under the click, or else the bar's start. Shift extends the selection
  and doesn't play. Click the waveform to open `MarkerEditor` around that time.
- Stopping a replay isn't immediate, so a click during playback is `queued`, and `Tick`
  starts it once the worker has stopped.
- `MarkerEditor` isn't migrated: `view/editor.rs` runs it on copies of the markers and
  `EditorState` (`kit::edited`) and sends `Msg::Editor` when they change.
- The tab scrolls itself below its toolbar: `results_dialog` gives it a bounded `Ui`
  rather than the scroll area the Statistics tab gets.
- Export runs `bg_report::export` on a thread (`Effect::Export`), and `sync` polls the
  result. `ReviewInput.settings` comes from `report_settings`, taken when the session
  ended.
- `sync` and `Tick` send messages only while a replay runs or the engine's running
  state changes, so an idle review doesn't keep the app repainting.

## Notebook screen

The left column is the shared `views::folder_browser` and the entry list
(`views::notebook::list`): each row has its colour swatch, name, tags, key / signature /
bars and a preview of the first two bars (one for a one-bar entry). Previews are
`ScoreBar`s built once per `(id, modified)` and cached by the screen. New / Rename /
Delete folder act on the selected folder; entries move with the "Move to" browser.

The right side shows the entry header (key, signature, tempo, Play / Stop, Audio / Click /
Chords toggles, Practice, Delete), `views::notebook::meta` (name, description, tags,
colour swatches, free notes) and `views::notebook::editor` (a tier-2 component). The
editor lays the entry out in rows of whole bars with a chord lane above the staff and trim
handles below (`editor.layout.xml`). It renders every bar (`render_all`) and dims what
lies outside the trim, so dragging a handle never removes bars from under the pointer;
the pending drag range lives in the editor's state and one trim edit is saved on release.
A handle's position and hit rect come from one `handle_x`, and a drag maps the pointer
through the row it is over, so a handle can cross rows. The Reset trim button clears it. Clicking a note selects it, Delete / Backspace
removes it, ←/→ move by the grid step, ↑/↓ change the pitch (Shift: an octave), `[` / `]`
change the length, A toggles the accent; the same actions are buttons above the staff.
Clicking the chord lane places or selects a chord; the field takes an extended numeral.
Dragging a trim handle sets the non-destructive trim, snapped to the grid. Notes outside
the trim stay in the file but are dimmed.

Playback builds a `Recording::from_clip`: the clip (sample 0 at transport
`bar0_start - audio.offset`) and the sounds of one pass of the entry, collected with
`timing_session::offline_sounds` from Notebook practice's own session logic. The logic
always has `play_targets` on, so the riff is on the piano's instrument slot; the Chords
toggle chooses whether the piano backing is built, and so takes effect on the next Play.
It then runs through the existing `AudioEngine::start_replay` with the instrument slot
always on and Click controlling the click. Space plays / stops unless a text field has the
keyboard. `sync.rs` ends the playback when the engine's session stops.

## Settings and persistence

- `bg-ui/src/settings.rs::SettingsStore` is one TOML file, `<config dir>/settings.toml`,
  with one table per module id. `get<T>(id)` returns defaults if the table is missing or
  invalid. `set` bumps the revision. `flush` writes atomically, called from
  `refresh_settings` and `on_exit`.
- Scoring tolerances are global (`pages/scoring.rs`), but what is scored belongs to
  the preset. Note length is a checkbox in the groove panel (`SessionConfig.score_length`).
  Basic chords' "Scoring" section has the target sources (groove, piano hits), chord
  fit and the checker.
- Other stores: presets (exercise config only, in the preset dirs; see the app shell
  section) and `state.json` for `AppState`, which remembers the selected preset by uuid.
- Changing anything in `AudioConfig` reopens the devices, so unrelated settings should
  get their own table.

To add a setting:
1. Write a struct with `#[serde(default)]` and `Default`, add an id constant in
   `pages/mod.rs`, and load it in `app/mod.rs`.
2. Add a section to a page in `crates/bass-gym/src/pages/`. The section is a view whose
   props are the settings struct and whose emission is the edited struct, built with
   `kit::edited`.
3. In the page's `ui`, for each emission, `settings.set` it and make the engine call
   that applies it (`ctx.engine.set_x()`), only when it changed. `pages/audio/mod.rs`
   and `pages/latency.rs` are the examples with engine calls.

## Visual checks

There are no snapshot tests. Use the `BASS_GYM_*` variables in
[README.md](README.md) to take a screenshot. For interaction, `kit::Rig` runs UI code in a
real `egui::Context` fed with input events. `views/marker_editor/tests.rs` shows a
harness that applies messages each frame as an owner would. Run the binary directly rather than through `cargo run` with `HOME` changed,
because rustup reads its toolchain from `HOME`.
