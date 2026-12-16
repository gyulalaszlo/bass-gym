//! An entry's metadata: name, description, tags, colour and free notes. A tier-1 view.

use egui::{Color32, RichText, Sense, Stroke, StrokeKind, Ui, vec2};

use crate::kit::{Emit, View, field};
use crate::theme::Tokens;
use crate::views::tags::parse_tags;
use crate::widgets::controls::text_field;

pub struct Meta;

pub struct Props<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub tags: &'a [String],
    pub colour: Option<u8>,
    pub notes_text: &'a str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub label: Color32,
    pub hint: Color32,
    pub field_width: f32,
    pub swatch: f32,
    pub swatch_gap: f32,
    pub frame: Stroke,
    pub selected_frame: Stroke,
    pub swatches: [Color32; 8],
}

impl Theme {
    pub fn new(t: &Tokens) -> Self {
        Self {
            label: t.dim(),
            hint: t.text().gamma_multiply(0.5),
            field_width: 260.0,
            swatch: 18.0,
            swatch_gap: 6.0,
            frame: Stroke::new(1.0, t.grid()),
            selected_frame: Stroke::new(2.0, t.cyan()),
            swatches: [
                t.green(),
                t.cyan(),
                t.amber(),
                t.red(),
                t.magenta(),
                t.text(),
                t.dim(),
                t.raised(),
            ],
        }
    }
}

impl From<&Tokens> for Theme {
    fn from(t: &Tokens) -> Self {
        Self::new(t)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Emission {
    Name(String),
    Description(String),
    Tags(Vec<String>),
    Colour(Option<u8>),
    NotesText(String),
}

impl View for Meta {
    type Props<'a> = Props<'a>;
    type Theme = Theme;
    type Emission = Emission;

    fn view(p: &Props, theme: &Theme, ui: &mut Ui, out: &mut Emit<Emission>) {
        egui::Grid::new("notebook_meta")
            .num_columns(2)
            .spacing([12.0, 6.0])
            .show(ui, |ui| {
                label(ui, theme, "Name");
                let name = p.name.to_owned();
                field(ui, &name, out, Emission::Name, |ui, v| {
                    ui.add(text_field(v).width(theme.field_width))
                });
                ui.end_row();

                label(ui, theme, "Description");
                let description = p.description.to_owned();
                field(ui, &description, out, Emission::Description, |ui, v| {
                    ui.add(text_field(v).width(theme.field_width))
                });
                ui.end_row();

                label(ui, theme, "Tags");
                let tags = p.tags.join(", ");
                field(
                    ui,
                    &tags,
                    out,
                    |v| Emission::Tags(parse_tags(&v)),
                    |ui, v| {
                        ui.add(
                            text_field(v)
                                .width(theme.field_width)
                                .hint("comma separated"),
                        )
                    },
                );
                ui.end_row();

                label(ui, theme, "Colour");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme.swatch_gap;
                    for (i, colour) in theme.swatches.iter().enumerate() {
                        let (rect, resp) = ui
                            .allocate_exact_size(vec2(theme.swatch, theme.swatch), Sense::click());
                        let selected = p.colour == Some(i as u8);
                        ui.painter().rect_filled(rect, 2.0, *colour);
                        ui.painter().rect_stroke(
                            rect,
                            2.0,
                            if selected {
                                theme.selected_frame
                            } else {
                                theme.frame
                            },
                            StrokeKind::Inside,
                        );
                        if resp.clicked() {
                            out.send(Emission::Colour(if selected {
                                None
                            } else {
                                Some(i as u8)
                            }));
                        }
                    }
                    if p.colour.is_none() {
                        ui.label(RichText::new("none").small().color(theme.hint));
                    }
                });
                ui.end_row();
            });
        ui.add_space(6.0);
        label(ui, theme, "Notes");
        let notes = p.notes_text.to_owned();
        field(ui, &notes, out, Emission::NotesText, |ui, v| {
            ui.add(
                egui::TextEdit::multiline(v)
                    .desired_width(theme.field_width)
                    .desired_rows(3),
            )
        });
    }
}

fn label(ui: &mut Ui, theme: &Theme, text: &str) {
    ui.label(RichText::new(text).small().color(theme.label));
}
