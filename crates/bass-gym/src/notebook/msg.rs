//! Everything that can happen to the notebook screen.

use std::path::PathBuf;

use bg_audio::ReplayHandle;
use bg_core::notebook::Edit;
use bg_core::preset::Scan;
use uuid::Uuid;

use bg_ui::views::notebook::meta;

pub enum Msg {
    /// The screen opened: find or make its store and scan.
    Open(PathBuf),
    /// Re-read the store, keeping the folder and selection.
    Rescan,
    Scanned(Scan),
    /// The store operation finished.
    StoreDone(Result<(), String>),

    SelectFolder(usize, PathBuf),
    Select(Uuid),
    FolderName(String),
    NewFolder(String),
    RenameFolder(String),
    DeleteFolder,
    MoveTo(usize, PathBuf),
    DeleteEntry,

    Edit(Edit),
    Meta(meta::Emission),

    TogglePlay,
    PlayStarted(ReplayHandle),
    Stopped,
    PlayFailed(String),
    PlayAudio(bool),
    PlayClick(bool),
    PlayChords(bool),

    Practice,
    PracticeReady(Uuid),
}
