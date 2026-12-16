//! How the notebook model changes. Pure except for the effects it asks for.

use bg_core::notebook::apply;
use bg_core::preset::Scan;
use chrono::Utc;

use bg_ui::kit::Emit;
use bg_ui::views::notebook::meta;

use super::effects::{Effect, PlayRequest};
use super::model::Model;
use super::msg::Msg;

pub fn update(model: &mut Model, msg: Msg, fx: &mut Emit<Effect>) {
    match msg {
        Msg::Open(dir) => {
            model.open(&dir);
            fx.send(Effect::Rescan {
                dir: model.data_dir.clone(),
            });
        }
        Msg::Rescan => fx.send(Effect::Rescan {
            dir: model.data_dir.clone(),
        }),
        Msg::Scanned(scan) => scanned(model, scan),
        Msg::StoreDone(result) => {
            model.message = Some(match result {
                Ok(()) => "Saved".into(),
                Err(e) => e,
            });
            fx.send(Effect::Rescan {
                dir: model.data_dir.clone(),
            });
        }
        Msg::SelectFolder(root, folder) => {
            model.folder = (root, folder);
            model.selected = None;
            model.envelope = None;
            model.working = None;
            model.rendered = None;
            model.score.clear();
            model.confirm_delete = None;
        }
        Msg::Select(id) => model.select(id),
        Msg::FolderName(name) => model.folder_name = name,
        Msg::NewFolder(name) => {
            let name = name.trim();
            if !name.is_empty() {
                fx.send(Effect::CreateFolder {
                    dir: model.data_dir.clone(),
                    rel: model.folder.1.join(name),
                });
            }
        }
        Msg::RenameFolder(name) => {
            let name = name.trim();
            if !name.is_empty() && !model.folder.1.as_os_str().is_empty() {
                fx.send(Effect::RenameFolder {
                    dir: model.data_dir.clone(),
                    rel: model.folder.1.clone(),
                    name: name.to_owned(),
                });
            }
        }
        Msg::DeleteFolder => {
            if !model.folder.1.as_os_str().is_empty() {
                fx.send(Effect::DeleteFolder {
                    dir: model.data_dir.clone(),
                    rel: model.folder.1.clone(),
                });
            }
        }
        Msg::MoveTo(root, folder) => {
            let Some(preset) = model.selected_preset() else {
                return;
            };
            let path = preset.path.clone();
            let id = preset.envelope.id;
            fx.send(Effect::Move {
                dir: model.data_dir.clone(),
                path,
                root,
                folder: folder.clone(),
            });
            model.folder = (root, folder);
            model.pending_select = Some(id);
        }
        Msg::DeleteEntry => {
            let Some(preset) = model.selected_preset() else {
                return;
            };
            if model.confirm_delete == Some(preset.envelope.id) {
                fx.send(Effect::Delete(preset.path.clone()));
                model.confirm_delete = None;
            } else {
                model.confirm_delete = model.selected;
            }
        }
        Msg::Edit(edit) => {
            if let Some(data) = &mut model.working {
                apply(data, edit);
            }
            model.rebuild_editor();
            save(model, fx);
        }
        Msg::Meta(emission) => {
            if let Some(envelope) = &mut model.envelope {
                match emission {
                    meta::Emission::Name(name) => envelope.name = name,
                    meta::Emission::Description(text) => envelope.description = text,
                    meta::Emission::Tags(tags) => envelope.tags = tags,
                    meta::Emission::Colour(colour) => {
                        if let Some(data) = &mut model.working {
                            data.colour = colour;
                        }
                    }
                    meta::Emission::NotesText(text) => {
                        if let Some(data) = &mut model.working {
                            data.notes_text = text;
                        }
                    }
                }
            }
            save(model, fx);
        }
        Msg::TogglePlay => {
            if model.playing.is_some() {
                fx.send(Effect::Stop);
            } else {
                start_play(model, fx);
            }
        }
        Msg::PlayStarted(handle) => model.playing = Some(handle),
        Msg::Stopped => model.playing = None,
        Msg::PlayFailed(e) => {
            model.playing = None;
            model.message = Some(e);
        }
        Msg::PlayAudio(on) => model.play_audio = on,
        Msg::PlayClick(on) => model.play_click = on,
        Msg::PlayChords(on) => model.play_chords = on,
        Msg::Practice => {
            if let Some(id) = model.selected {
                model.practice = Some(id);
                fx.send(Effect::Practice(id));
            }
        }
        Msg::PracticeReady(id) => model.practice = Some(id),
    }
}

fn scanned(model: &mut Model, scan: Scan) {
    model.scan = scan;
    model.rebuild_all_previews();
    if let Some(id) = model.pending_select.take() {
        model.select(id);
    }
    if let Some(id) = model.selected
        && !model.scan.presets.iter().any(|p| p.envelope.id == id)
    {
        model.selected = None;
        model.envelope = None;
        model.working = None;
        model.rendered = None;
        model.score.clear();
    }
}

/// Stores the working entry, and updates the local scan and preview immediately.
fn save(model: &mut Model, fx: &mut Emit<Effect>) {
    let Some(data) = model.working.clone() else {
        return;
    };
    let Some(mut envelope) = model.envelope.clone() else {
        return;
    };
    envelope.data = serde_json::to_value(&data).unwrap_or_default();
    envelope.modified = Utc::now();
    let Some(path) = model.selected_preset().map(|p| p.path.clone()) else {
        return;
    };
    if let Some(preset) = model
        .scan
        .presets
        .iter_mut()
        .find(|p| p.envelope.id == envelope.id)
    {
        preset.envelope = envelope.clone();
    }
    let id = envelope.id;
    model.envelope = Some(envelope.clone());
    model.rebuild_preview(id);
    fx.send(Effect::Save {
        path,
        envelope: Box::new(envelope),
    });
}

fn start_play(model: &mut Model, fx: &mut Emit<Effect>) {
    let Some(entry) = model.working.clone() else {
        return;
    };
    let Some(preset) = model.selected_preset() else {
        return;
    };
    let audio = if model.play_audio {
        entry
            .audio
            .as_ref()
            .map(|audio| (preset.path.with_file_name(&audio.file), audio.offset))
    } else {
        None
    };
    let request = PlayRequest {
        entry,
        audio,
        click: model.play_click,
        chords: model.play_chords,
        a4: model.a4,
    };
    fx.send(Effect::Play(Box::new(request)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use uuid::Uuid;

    #[test]
    fn rescan_keeps_the_selection_and_asks_for_one_scan() {
        let mut model = Model::default();
        let id = Uuid::new_v4();
        model.selected = Some(id);
        model.data_dir = Some(PathBuf::from("/tmp/notebook-test"));
        let mut fx = Emit::new();
        update(&mut model, Msg::Rescan, &mut fx);
        assert_eq!(model.selected, Some(id));
        let effects = fx.into_vec();
        assert_eq!(effects.len(), 1);
        assert!(matches!(
            effects.as_slice(),
            [Effect::Rescan { dir: Some(_) }]
        ));
    }
}
