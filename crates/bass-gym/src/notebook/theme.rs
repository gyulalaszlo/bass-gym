//! The notebook screen's themes: its views' themes and the panel's own look.

use bg_ui::egui::Color32;
use bg_ui::theme::Tokens;
use bg_ui::views::folder_browser;
use bg_ui::views::notebook::{editor, list, meta, preview};

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub preview: preview::Theme,
    pub list: list::Theme,
    pub meta: meta::Theme,
    pub editor: editor::Theme,
    pub browser: folder_browser::Theme,
    pub title: Color32,
    pub hint: Color32,
    pub message: Color32,
    pub error: Color32,
    pub left_width: f32,
}

impl Theme {
    pub fn new(t: &Tokens) -> Self {
        Self {
            preview: preview::Theme::new(t),
            list: list::Theme::new(t),
            meta: meta::Theme::new(t),
            editor: editor::Theme::new(t),
            browser: folder_browser::Theme::default(),
            title: t.cyan(),
            hint: t.dim(),
            message: t.green(),
            error: t.red(),
            left_width: t.em(300.0),
        }
    }
}

impl From<&Tokens> for Theme {
    fn from(t: &Tokens) -> Self {
        Self::new(t)
    }
}
