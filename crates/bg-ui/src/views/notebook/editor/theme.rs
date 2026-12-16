//! How the notebook editor looks.

use egui::{Color32, FontId, Stroke};

use crate::theme::Tokens;
use crate::widgets::score;

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub spacing: f32,
    pub chord_height: f32,
    pub trim_height: f32,
    pub row_gap: f32,
    pub controls_height: f32,
    /// The trimmed-out parts of the entry.
    pub trim_outside: Color32,
    /// The trim handles and their line.
    pub trim: Color32,
    pub trim_active: Color32,
    pub chord: Color32,
    pub selected: Stroke,
    pub label: Color32,
    pub hint: Color32,
    pub error: Color32,
    pub chord_font: FontId,
    pub score: score::Theme,
}

impl Theme {
    pub fn new(t: &Tokens) -> Self {
        Self {
            spacing: t.em(7.0),
            chord_height: t.em(18.0),
            trim_height: t.em(16.0),
            row_gap: t.em(8.0),
            controls_height: t.em(46.0),
            trim_outside: t.bg().gamma_multiply(0.55),
            trim: t.amber(),
            trim_active: t.cyan(),
            chord: t.cyan(),
            selected: Stroke::new(2.0, t.magenta()),
            label: t.dim(),
            hint: t.text().gamma_multiply(0.5),
            error: t.red(),
            chord_font: t.prop(12.0),
            score: score::Theme::from(t),
        }
    }
}

impl From<&Tokens> for Theme {
    fn from(t: &Tokens) -> Self {
        Self::new(t)
    }
}
