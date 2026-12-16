//! The toolbar: start / stop, results, the chord now and next, the session settings,
//! and the progression and piano menus.

use bg_ui::icons;
use bg_ui::kit::{self, Component, Emit};
use bg_ui::views::tap_tempo::TapTempo;
use bg_ui::widgets::session_panel::session_toolbar;
use bg_ui::widgets::toolbar::{Item, Toolbar};

use super::config::{piano, progression};
use super::status::StatusLine;
use crate::basic_chords::model::Kind;
use crate::basic_chords::msg::Msg;
use crate::basic_chords::props;
use crate::basic_chords::theme::Theme;

pub fn toolbar(p: &props::Toolbar, theme: &Theme, tb: &mut Toolbar, out: &mut Emit<Msg>) {
    if tb.at(Item::Transport, |tb| tb.transport(p.running)) {
        out.send(Msg::Transport);
    }
    if tb.at(Item::Results, |tb| {
        tb.results_button(p.has_results && !p.running)
    }) {
        out.send(Msg::OpenResults);
    }
    tb.at(Item::Status, |tb| {
        if let Some(status) = &p.status {
            kit::show::<StatusLine>(tb.ui(), "status", status, &theme.status);
        }
    });
    let edited = tb.group(!p.running, |tb| {
        // Tap tempo, as tall as the toolbar's buttons. Its messages go through the
        // exercise, which keeps its state.
        let tap = theme.tap.with_height(tb.theme().button_height);
        let mut taps = Emit::new();
        tb.at(Item::Tap, |tb| {
            TapTempo::view(p.tap, &(), &tap, tb.ui(), &mut taps)
        });
        out.extend_map(taps, Msg::Tap);
        let edited = session_toolbar(tb, &theme.session, p.session);
        if p.kind == Kind::Notebook {
            notebook_menus(p, theme, tb, out);
        } else {
            menus(p, theme, tb, out);
        }
        edited
    });
    if let Some(cfg) = edited {
        out.send(Msg::Session(Box::new(cfg)));
    }
}

/// Width of the progression and piano menus.
const MENU_WIDTH: f32 = 380.0;

/// Fixed width of the progression menu's label, so new numerals (e.g. from Jazziness)
/// don't move the piano menu.
const PROGRESSION_LABEL_WIDTH: f32 = 150.0;

/// The progression menu, next to the key, and the piano menu.
fn menus(p: &props::Toolbar, theme: &Theme, tb: &mut Toolbar, out: &mut Emit<Msg>) {
    let d = p.data;
    let label = (
        p.progression_label.clone(),
        // tb.theme().menu_label_font.clone(),
        tb.theme().summary_font.clone(),
    );
    let msgs = tb.at(Item::Progression, |tb| {
        tb.menu_labelled(
            "bc_progression",
            label,
            "Progression",
            false,
            Some(PROGRESSION_LABEL_WIDTH),
            MENU_WIDTH,
            |ui| {
                let props = progression::Props {
                    progression: &d.progression,
                    chord_length: d.chord_length,
                    seed: d.seed,
                    new_seed_each_start: d.new_seed_each_start,
                    key: &d.session.key,
                    run_seed: p.run_seed,
                };
                kit::show::<progression::Progression>(ui, "progression", &props, &theme.form)
            },
        )
    });
    if let Some(msgs) = msgs {
        out.extend_map(msgs, Msg::Progression);
    }
    piano_menu(p, theme, tb, out);
}

/// The piano menu, shared by both Kinds.
fn piano_menu(p: &props::Toolbar, theme: &Theme, tb: &mut Toolbar, out: &mut Emit<Msg>) {
    let d = p.data;
    let msgs = tb.at(Item::Piano, |tb| {
        tb.menu(
            "bc_piano",
            icons::PIANO_KEYS,
            "Piano",
            false,
            MENU_WIDTH,
            |ui| {
                let props = piano::Props {
                    piano: &d.piano,
                    keyboard: &d.keyboard,
                    targets: p.kind == Kind::Notebook,
                };
                kit::show::<piano::Piano>(ui, "piano", &props, &theme.form)
            },
        )
    });
    if let Some(msgs) = msgs {
        out.extend_map(msgs, Msg::Piano);
    }
}

/// Notebook practice: the Entry menu, and the shared piano menu.
fn notebook_menus(p: &props::Toolbar, theme: &Theme, tb: &mut Toolbar, out: &mut Emit<Msg>) {
    let label = (
        p.notebook_name.unwrap_or("Entry").to_owned(),
        tb.theme().summary_font.clone(),
    );
    let msgs = tb.at(Item::Progression, |tb| {
        tb.menu_labelled(
            "bc_entry",
            label,
            "Notebook entry",
            false,
            Some(PROGRESSION_LABEL_WIDTH),
            MENU_WIDTH,
            |ui| {
                let mut msgs: Vec<Msg> = Vec::new();
                let entries: Vec<(uuid::Uuid, String)> = p
                    .data_dir
                    .map(|dir| {
                        let store = bg_core::notebook::store(&dir.join("notebook"));
                        bg_core::notebook::scan(&store)
                            .presets
                            .into_iter()
                            .map(|p| (p.envelope.id, p.envelope.name))
                            .collect()
                    })
                    .unwrap_or_default();
                ui.label("Entry");
                for (id, name) in entries {
                    if ui
                        .selectable_label(p.notebook_entry == Some(id), name)
                        .clicked()
                    {
                        msgs.push(Msg::Entry(id));
                    }
                }
                ui.separator();
                let mut settings = p.data.notebook.clone().unwrap_or_default();
                if ui
                    .checkbox(&mut settings.score_pitch, "Score pitch")
                    .changed()
                {
                    msgs.push(Msg::ScorePitch(settings.score_pitch));
                }
                ui.label(
                    bg_ui::egui::RichText::new("Ghost notes are never targets")
                        .small()
                        .color(theme.form.note),
                );
                msgs
            },
        )
    });
    if let Some(msgs) = msgs {
        for msg in msgs {
            out.send(msg);
        }
    }
    piano_menu(p, theme, tb, out);
}
