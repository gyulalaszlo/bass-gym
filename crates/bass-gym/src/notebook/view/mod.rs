//! The notebook screen: folders and entries on the left, the selected entry on the right.

use bg_core::notebook::EntryData;
use bg_ui::egui::{RichText, Ui};
use bg_ui::kit::{self, Emit, field};
use bg_ui::views::folder_browser::{self, Browser};
use bg_ui::views::notebook::{editor, list, meta};
use bg_ui::widgets::button::button;
use bg_ui::widgets::controls::{checkbox, text_field};

use super::model::Model;
use super::msg::Msg;
use super::theme::Theme;

pub fn view(model: &mut Model, theme: &Theme, ui: &mut Ui, out: &mut Emit<Msg>) {
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(theme.left_width);
            left(model, theme, ui, out);
        });
        ui.separator();
        ui.vertical(|ui| right(model, theme, ui, out));
    });
}

fn left(model: &mut Model, theme: &Theme, ui: &mut Ui, out: &mut Emit<Msg>) {
    let roots = model.roots();
    let picked = kit::show::<Browser>(
        ui,
        "nb_folder",
        &folder_browser::Props {
            roots: &roots,
            folders: &model.scan.folders,
            selected: &model.folder,
            width: theme.left_width - 8.0,
        },
        &theme.browser,
    );
    for (root, folder) in picked {
        out.send(Msg::SelectFolder(root, folder));
    }
    ui.horizontal(|ui| {
        let mut name = model.folder_name.clone();
        if ui
            .add(text_field(&mut name).width(140.0).hint("folder name"))
            .changed()
        {
            out.send(Msg::FolderName(name));
        }
        if ui.add(button("New")).clicked() {
            out.send(Msg::NewFolder(model.folder_name.clone()));
        }
    });
    ui.horizontal(|ui| {
        let in_folder = !model.folder.1.as_os_str().is_empty();
        if ui
            .add_enabled(in_folder, button("Rename"))
            .on_hover_text("Rename the selected folder")
            .clicked()
        {
            out.send(Msg::RenameFolder(model.folder_name.clone()));
        }
        if ui.add_enabled(in_folder, button("Delete folder")).clicked() {
            out.send(Msg::DeleteFolder);
        }
    });
    ui.add_space(6.0);

    let mut rows = Vec::new();
    for preset in model.presets() {
        let Ok(data) = serde_json::from_value::<EntryData>(preset.envelope.data.clone()) else {
            continue;
        };
        rows.push(list::Row {
            id: preset.envelope.id,
            name: preset.envelope.name.clone(),
            tags: preset.envelope.tags.clone(),
            key: data.key,
            sig: data.sig,
            bars: data.bars,
            colour: data
                .colour
                .and_then(|i| theme.meta.swatches.get(i as usize).copied()),
            preview: model.preview(preset.envelope.id),
        });
    }
    for emission in kit::show::<list::List>(
        ui,
        "nb_list",
        &list::Props {
            rows: &rows,
            selected: model.selected,
        },
        &theme.list,
    ) {
        match emission {
            list::Emission::Select(id) => out.send(Msg::Select(id)),
            list::Emission::Practice(id) => {
                out.send(Msg::Select(id));
                out.send(Msg::Practice);
            }
        }
    }
}

fn right(model: &mut Model, theme: &Theme, ui: &mut Ui, out: &mut Emit<Msg>) {
    let (Some(envelope), Some(data)) = (model.envelope.clone(), model.working.clone()) else {
        ui.add_space(20.0);
        ui.label(
            RichText::new(
                "Select bars in a session's Score + Audio tab and choose Add to notebook.",
            )
            .color(theme.hint),
        );
        if let Some(message) = &model.message {
            ui.label(RichText::new(message).small().color(theme.message));
        }
        return;
    };
    if let Some(rendered) = &model.rendered {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&envelope.name).heading().color(theme.title));
            ui.label(
                RichText::new(format!(
                    "{} · {}/{} · {:.0} BPM",
                    data.key.short_name(),
                    data.sig.num,
                    data.sig.den,
                    data.tempo
                ))
                .small()
                .color(theme.hint),
            );
            let playing = model.playing.is_some();
            if ui
                .add(button(if playing { "Stop" } else { "Play" }))
                .on_hover_text("Plays the entry (Space)")
                .clicked()
            {
                out.send(Msg::TogglePlay);
            }
            field(ui, &model.play_audio, out, Msg::PlayAudio, |ui, v| {
                checkbox(ui, v, "Audio")
            });
            field(ui, &model.play_click, out, Msg::PlayClick, |ui, v| {
                checkbox(ui, v, "Click")
            });
            field(ui, &model.play_chords, out, Msg::PlayChords, |ui, v| {
                checkbox(ui, v, "Chords")
            })
            .on_hover_text("Takes effect on the next Play");
            if ui.add(button("Practice")).clicked() {
                out.send(Msg::Practice);
            }
            if ui
                .add(button(if model.confirm_delete == model.selected {
                    "Delete entry?"
                } else {
                    "Delete entry"
                }))
                .clicked()
            {
                out.send(Msg::DeleteEntry);
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Move to").small().color(theme.hint));
            let roots = model.roots();
            let picked = kit::show::<Browser>(
                ui,
                "nb_move",
                &folder_browser::Props {
                    roots: &roots,
                    folders: &model.scan.folders,
                    selected: &model.folder,
                    width: 220.0,
                },
                &theme.browser,
            );
            for (root, folder) in picked {
                out.send(Msg::MoveTo(root, folder));
            }
            if let Some(message) = &model.message {
                ui.label(RichText::new(message).small().color(theme.message));
            }
        });
        ui.separator();

        let meta_out = kit::show::<meta::Meta>(
            ui,
            "nb_meta",
            &meta::Props {
                name: &envelope.name,
                description: &envelope.description,
                tags: &envelope.tags,
                colour: data.colour,
                notes_text: &data.notes_text,
            },
            &theme.meta,
        );
        for emission in meta_out {
            out.send(Msg::Meta(emission));
        }
        ui.separator();

        let props = editor::Props {
            data: &data,
            score: &model.score,
            rendered,
        };
        let emissions =
            kit::mount::<editor::Editor>(ui, "nb_editor", &mut model.editor, &props, &theme.editor);
        for emission in emissions {
            match emission {
                editor::Emission::Edit(edit) => out.send(Msg::Edit(edit)),
            }
        }
    } else {
        ui.label(RichText::new("This entry can't be shown.").color(theme.error));
    }
}
