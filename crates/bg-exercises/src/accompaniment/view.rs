//! The Piano menu: how the simulated player comps, how it sounds, and the keyboard
//! display, as three captioned blocks. A tier-1 view, shared by Basic chords and
//! Notebook practice.

use bg_core::harmony::{self, comp};
use bg_ui::egui::{self, Ui};
use bg_ui::kit::{Emit, View, edited, field};
use bg_ui::theme::{FormTheme, caption};
use bg_ui::views::keyboard::{self, KeyLabels};
use bg_ui::widgets::button::selectable_value;
use bg_ui::widgets::controls::{checkbox, dropdown, dropdown_value, slider_field};
use serde::{Deserialize, Serialize};

use super::settings::PianoSettings;

/// The keyboard display's settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyboardOptions {
    /// The keyboard is shown at all.
    pub visible: bool,
    pub keys: u32,
    pub labels: KeyLabels,
    /// Outline the next chord shortly before it starts.
    pub ghost_next: bool,
    /// Hide chord names, to practise reading the keyboard.
    pub hide_chord_names: bool,
    pub show_bass: bool,
}

impl Default for KeyboardOptions {
    fn default() -> Self {
        Self {
            visible: true,
            keys: 49,
            labels: KeyLabels::Octaves,
            ghost_next: true,
            hide_chord_names: false,
            show_bass: true,
        }
    }
}

pub struct Piano;

pub struct Props<'a> {
    pub piano: &'a PianoSettings,
    pub keyboard: &'a KeyboardOptions,
    /// The exercise has pitched targets the piano can play.
    pub targets: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Emission {
    Comp(String),
    Jazziness(f32),
    Width(f32),
    CenterOctave(i8),
    Humanize(f32),
    PianoVolume(f32),
    Velocity(f32),
    PlayTargets(bool),
    TargetVelocity(f32),
    Release(f32),
    Keyboard(KeyboardOptions),
}

const JAZZ_LEVELS: [&str; 4] = [
    "Triads in close position, root in the left hand",
    "Seventh chords with smooth inversions",
    "Ninths, open (drop-2) voicings, left-hand shells",
    "Rich colour (9/11/13), rootless voicings, anticipations",
];

fn jazz_description(j: f32) -> &'static str {
    JAZZ_LEVELS[((j * 4.0) as usize).min(3)]
}

const WIDTH_LEVELS: [&str; 5] = [
    "One hand, close voicings",
    "Mostly one hand, sometimes two",
    "Two hands: bass and fifth below, chord above",
    "Two hands, sometimes doubled in octaves",
    "Two hands, doubled in octaves: big and full",
];

fn width_description(w: f32) -> &'static str {
    WIDTH_LEVELS[match w {
        w if w < 0.05 => 0,
        w if w < 0.95 => 1,
        w if w < 1.05 => 2,
        w if w < 1.95 => 3,
        _ => 4,
    }]
}

/// One of `all` as a small wrapped note, in a box sized for the largest of them, so
/// dragging the slider above it never resizes (and so moves) the menu.
fn steady_note(ui: &mut Ui, all: &[&str], text: &str, color: egui::Color32) {
    let font = egui::TextStyle::Small.resolve(ui.style());
    let wrap = ui.available_width();
    let layout =
        |ui: &Ui, s: &str| ui.fonts_mut(|f| f.layout(s.to_owned(), font.clone(), color, wrap));
    let size = all
        .iter()
        .map(|s| layout(ui, s).size())
        .fold(egui::Vec2::ZERO, egui::Vec2::max);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let galley = layout(ui, text);
    ui.painter().galley(rect.min, galley, color);
}

/// A 0..1 setting shown as a percentage, sending `msg` with the 0..1 value.
fn percent(
    ui: &mut Ui,
    value: f32,
    max: f32,
    step: f64,
    out: &mut Emit<Emission>,
    msg: fn(f32) -> Emission,
) -> egui::Response {
    field(
        ui,
        &(value * 100.0),
        out,
        |pct| msg(pct / 100.0),
        |ui, v| ui.add(slider_field(v, 0.0..=max).step_by(step).suffix("%")),
    )
}

impl View for Piano {
    type Props<'a> = Props<'a>;
    type Theme = FormTheme;
    type Emission = Emission;

    fn view(p: &Props, theme: &FormTheme, ui: &mut Ui, out: &mut Emit<Emission>) {
        let piano = p.piano;
        caption(ui, "Comping");
        egui::Grid::new("ac_piano_comp")
            .num_columns(2)
            .spacing(theme.grid_spacing)
            .show(ui, |ui| {
                ui.label("Comping");
                let name = comp::PATTERNS
                    .iter()
                    .find(|c| c.0 == piano.comp)
                    .map_or("?", |c| c.1);
                let picked = edited(&piano.comp, |c| {
                    dropdown(ui, "ac_comp", name, |ui| {
                        for (id, name) in comp::PATTERNS {
                            selectable_value(ui, c, id.to_owned(), name);
                        }
                    });
                });
                if let Some(c) = picked {
                    out.send(Emission::Comp(c));
                }
                ui.end_row();

                ui.label("Jazziness");
                percent(ui, piano.jazziness, 100.0, 5.0, out, Emission::Jazziness);
                ui.end_row();
                ui.label("");
                steady_note(
                    ui,
                    &JAZZ_LEVELS,
                    jazz_description(piano.jazziness),
                    theme.note,
                );
                ui.end_row();

                ui.label("Width");
                percent(ui, piano.width, 200.0, 10.0, out, Emission::Width).on_hover_text(
                    "0% one hand · 100% two hands · 200% two hands with octave doublings; in between mixes them",
                );
                ui.end_row();
                ui.label("");
                steady_note(ui, &WIDTH_LEVELS, width_description(piano.width), theme.note);
                ui.end_row();

                ui.label("Register");
                field(
                    ui,
                    &piano.center_octave,
                    out,
                    Emission::CenterOctave,
                    |ui, v| {
                        dropdown_value(ui, "ac_octave", v, 2..=6i8, |o| {
                            match o - harmony::voicing::CENTER_OCTAVE {
                                0 => "Middle (default)".to_owned(),
                                n => {
                                    format!("{n:+} octave{}", if n.abs() == 1 { "" } else { "s" })
                                }
                            }
                        })
                    },
                );
                ui.end_row();

                ui.label("Humanize");
                percent(ui, piano.humanize, 100.0, 5.0, out, Emission::Humanize)
                    .on_hover_text("Small random changes in timing, chord rolls and dynamics");
                ui.end_row();
            });

        ui.add_space(theme.group_gap);
        caption(ui, "Sound");
        egui::Grid::new("ac_piano_sound")
            .num_columns(2)
            .spacing(theme.grid_spacing)
            .show(ui, |ui| {
                ui.label("Volume");
                field(
                    ui,
                    &piano.piano_volume,
                    out,
                    Emission::PianoVolume,
                    |ui, v| ui.add(egui::Slider::new(v, 0.0..=1.0).show_value(false)),
                );
                ui.end_row();

                ui.label("Velocity");
                field(ui, &piano.velocity, out, Emission::Velocity, |ui, v| {
                    ui.add(egui::Slider::new(v, 0.2..=1.5).show_value(false))
                })
                .on_hover_text("Scales how hard every comp hit is played");
                ui.end_row();

                if p.targets {
                    ui.label("Target notes");
                    field(
                        ui,
                        &piano.play_targets,
                        out,
                        Emission::PlayTargets,
                        |ui, v| checkbox(ui, v, "Play"),
                    )
                    .on_hover_text("Play the exercise's pitched targets as piano notes");
                    ui.end_row();

                    ui.label("Target velocity");
                    ui.add_enabled_ui(piano.play_targets, |ui| {
                        field(
                            ui,
                            &piano.target_velocity,
                            out,
                            Emission::TargetVelocity,
                            |ui, v| ui.add(egui::Slider::new(v, 0.1..=1.0).show_value(false)),
                        );
                    });
                    ui.end_row();
                }

                ui.label("Release");
                field(ui, &piano.release, out, Emission::Release, |ui, v| {
                    ui.add(
                        slider_field(v, 0.015..=3.0)
                            .logarithmic()
                            .decimals(2)
                            .suffix("s"),
                    )
                })
                .on_hover_text(
                    "Lets sampled piano notes ring on after they end, until the next chord \
                     attack, so the harmony stays in the air at slow tempos",
                );
                ui.end_row();
            });
        ui.add_space(theme.group_gap);
        caption(ui, "Display");
        let k = p.keyboard;
        let keyboard = edited(k, |k| {
            checkbox(ui, &mut k.visible, "Show the keyboard");
            ui.add_enabled_ui(k.visible, |ui| {
                egui::Grid::new("ac_piano_keyboard")
                    .num_columns(2)
                    .spacing(theme.grid_spacing)
                    .show(ui, |ui| {
                        ui.label("Keyboard");
                        dropdown(ui, "ac_keys", format!("{} keys", k.keys), |ui| {
                            for (n, _, _) in keyboard::SIZES {
                                selectable_value(ui, &mut k.keys, n, format!("{n} keys"));
                            }
                        });
                        ui.end_row();
                        ui.label("Key labels");
                        dropdown(ui, "ac_labels", k.labels.label(), |ui| {
                            for l in KeyLabels::ALL {
                                selectable_value(ui, &mut k.labels, l, l.label());
                            }
                        });
                        ui.end_row();
                    });
                checkbox(ui, &mut k.ghost_next, "Outline the next chord");
                checkbox(ui, &mut k.show_bass, "Show my bass note");
            });
            // Also hides them in the strip and the status, so it works without the
            // keyboard too.
            checkbox(
                ui,
                &mut k.hide_chord_names,
                "Hide chord names (read the keyboard)",
            );
        });
        if let Some(k) = keyboard {
            out.send(Emission::Keyboard(k));
        }
    }
}
