//! What the notebook screen remembers.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use bg_audio::ReplayHandle;
use bg_core::notebook::{self, EntryData, Rendered};
use bg_core::preset::{PresetEnvelope, PresetStore, Scan, StoredPreset};
use bg_core::score::ScoreBar;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use bg_ui::views::notebook::editor;

pub struct Model {
    pub store: Option<PresetStore>,
    /// The app's data dir, kept for effects.
    pub data_dir: Option<PathBuf>,
    pub a4: f32,
    pub scan: Scan,
    pub folder: (usize, PathBuf),
    pub selected: Option<Uuid>,
    /// The selected entry's envelope (metadata) and working data.
    pub envelope: Option<PresetEnvelope>,
    pub working: Option<EntryData>,
    /// The editor's selection and grid.
    pub editor: editor::State,
    /// The selected entry's score, rebuilt when it is loaded or edited.
    pub rendered: Option<Rendered>,
    pub score: Vec<ScoreBar>,
    /// Cached first bars per entry, with the modified date they were made for.
    pub previews: HashMap<Uuid, (DateTime<Utc>, Vec<ScoreBar>)>,
    pub playing: Option<ReplayHandle>,
    pub play_audio: bool,
    pub play_click: bool,
    pub play_chords: bool,
    pub message: Option<String>,
    pub confirm_delete: Option<Uuid>,
    /// Set for the shell: practice this entry now.
    pub practice: Option<Uuid>,
    /// The folder-name field.
    pub folder_name: String,
    /// Select this entry once the next scan arrives.
    pub pending_select: Option<Uuid>,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            store: None,
            data_dir: None,
            a4: 440.0,
            scan: Scan::default(),
            folder: (0, PathBuf::new()),
            selected: None,
            envelope: None,
            working: None,
            editor: editor::State::default(),
            rendered: None,
            score: Vec::new(),
            previews: HashMap::new(),
            playing: None,
            play_audio: true,
            play_click: true,
            play_chords: true,
            message: None,
            confirm_delete: None,
            practice: None,
            folder_name: String::new(),
            pending_select: None,
        }
    }
}

impl Model {
    pub fn open(&mut self, data_dir: &Path) {
        self.data_dir = Some(data_dir.to_path_buf());
        self.store = Some(notebook::store(&data_dir.join("notebook")));
        self.folder = (0, PathBuf::new());
        self.selected = None;
        self.envelope = None;
        self.working = None;
        self.rendered = None;
        self.score.clear();
    }

    pub fn roots(&self) -> Vec<String> {
        self.store
            .as_ref()
            .map(|s| {
                (0..s.roots().len())
                    .map(|_| "Notebook".to_owned())
                    .collect()
            })
            .unwrap_or_else(|| vec!["Notebook".to_owned()])
    }

    pub fn presets(&self) -> impl Iterator<Item = &StoredPreset> {
        self.scan
            .presets
            .iter()
            .filter(|p| (p.root, &p.folder) == (self.folder.0, &self.folder.1))
    }

    pub fn selected_preset(&self) -> Option<&StoredPreset> {
        let id = self.selected?;
        self.scan.presets.iter().find(|p| p.envelope.id == id)
    }

    pub fn preview(&self, id: Uuid) -> &[ScoreBar] {
        self.previews
            .get(&id)
            .map_or(&[], |(_, bars)| bars.as_slice())
    }

    /// Selects an entry by id, loading its data and rebuilding its score.
    pub fn select(&mut self, id: Uuid) {
        let Some(preset) = self.scan.presets.iter().find(|p| p.envelope.id == id) else {
            return;
        };
        let data: EntryData =
            serde_json::from_value(preset.envelope.data.clone()).unwrap_or_default();
        self.selected = Some(id);
        self.envelope = Some(preset.envelope.clone());
        self.working = Some(data);
        self.editor = editor::State::default();
        self.confirm_delete = None;
        self.rebuild_editor();
    }

    /// Rebuilds the selected entry's score from its working data.
    pub fn rebuild_editor(&mut self) {
        let Some(data) = &self.working else {
            self.rendered = None;
            self.score.clear();
            return;
        };
        let rendered = data.render_all(data.key, data.tempo, 0.0);
        let chords = EntryData::score_chords(&rendered);
        let score = bg_core::score::build(&bg_core::score::ScoreInput {
            bars: &rendered.bars,
            matcher: &rendered.matcher,
            chords: &chords,
            scale: Some(data.key),
            a4: 440.0,
            until: f64::INFINITY,
        });
        self.rendered = Some(rendered);
        self.score = score;
    }

    /// Rebuilds the preview of entry `id` from its current data.
    pub fn rebuild_preview(&mut self, id: Uuid) {
        let Some(preset) = self.scan.presets.iter().find(|p| p.envelope.id == id) else {
            return;
        };
        let Ok(data) = serde_json::from_value::<EntryData>(preset.envelope.data.clone()) else {
            return;
        };
        let rendered = data.render(data.key, data.tempo, 0.0);
        let chords = EntryData::score_chords(&rendered);
        let score = bg_core::score::build(&bg_core::score::ScoreInput {
            bars: &rendered.bars,
            matcher: &rendered.matcher,
            chords: &chords,
            scale: Some(data.key),
            a4: 440.0,
            until: f64::INFINITY,
        });
        let n = (data.preview_bars() as usize).min(score.len());
        self.previews
            .insert(id, (preset.envelope.modified, score[..n].to_vec()));
    }

    pub fn rebuild_all_previews(&mut self) {
        let ids: Vec<Uuid> = self.scan.presets.iter().map(|p| p.envelope.id).collect();
        self.previews.clear();
        for id in ids {
            self.rebuild_preview(id);
        }
    }
}
