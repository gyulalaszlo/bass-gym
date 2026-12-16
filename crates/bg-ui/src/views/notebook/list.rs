//! The notebook's entry list: one row per entry, with its colour, name, tags, key and a
//! short score preview. A tier-1 view.

use bg_core::TimeSignature;
use bg_core::harmony::Scale;
use bg_core::score::ScoreBar;
use egui::{Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind, Ui, vec2};
use uuid::Uuid;

use crate::icons;
use crate::kit::{Emit, View};
use crate::theme::Tokens;
use crate::views::notebook::preview;
use crate::widgets::button::button;

pub struct List;

pub struct Row<'a> {
    pub id: Uuid,
    pub name: String,
    pub tags: Vec<String>,
    pub key: Scale,
    pub sig: TimeSignature,
    pub bars: u32,
    pub colour: Option<Color32>,
    pub preview: &'a [ScoreBar],
}

pub struct Props<'a> {
    pub rows: &'a [Row<'a>],
    pub selected: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub name: Color32,
    pub selected_name: Color32,
    pub meta: Color32,
    pub tag: Color32,
    pub tag_fill: Color32,
    pub selected_fill: Color32,
    pub frame: Stroke,
    pub selected_frame: Stroke,
    pub stripe: f32,
    pub info_width: f32,
    pub padding: f32,
    pub gap: f32,
    pub name_font: FontId,
    pub meta_font: FontId,
    pub tag_font: FontId,
    pub preview: preview::Theme,
}

impl Theme {
    pub fn new(t: &Tokens) -> Self {
        Self {
            name: t.cyan(),
            selected_name: t.text(),
            meta: t.dim(),
            tag: t.text(),
            tag_fill: t.raised(),
            selected_fill: t.cyan().gamma_multiply(0.12),
            frame: Stroke::new(1.0, t.grid()),
            selected_frame: Stroke::new(1.5, t.cyan()),
            stripe: t.em(5.0),
            info_width: t.em(230.0),
            padding: t.em(8.0),
            gap: t.em(6.0),
            name_font: t.prop(17.0),
            meta_font: t.mono(11.0),
            tag_font: t.prop(11.0),
            preview: preview::Theme::new(t),
        }
    }
}

impl From<&Tokens> for Theme {
    fn from(t: &Tokens) -> Self {
        Self::new(t)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emission {
    Select(Uuid),
    Practice(Uuid),
}

impl View for List {
    type Props<'a> = Props<'a>;
    type Theme = Theme;
    type Emission = Emission;

    fn view(p: &Props, theme: &Theme, ui: &mut Ui, out: &mut Emit<Emission>) {
        if p.rows.is_empty() {
            ui.label(RichText::new("No entries in this folder.").color(theme.meta));
            return;
        }
        for row in p.rows {
            let preview_h = preview::height(row.preview, &theme.preview);
            let height = info_height(theme) + preview_h + 2.0 * theme.padding;
            let (rect, resp) =
                ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
            ui.add_space(theme.gap);
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let selected = p.selected == Some(row.id);
            paint_row(ui, rect, row, theme, selected);
            let practice = Rect::from_min_size(
                egui::pos2(
                    rect.right() - theme.padding - 26.0,
                    rect.top() + theme.padding,
                ),
                vec2(26.0, 20.0),
            );
            if ui
                .put(practice, button(icons::PLAY).min_size(practice.size()))
                .on_hover_text("Practise this entry")
                .clicked()
            {
                out.send(Emission::Practice(row.id));
            }
            if resp.clicked() {
                out.send(Emission::Select(row.id));
            }
        }
    }
}

/// The text block above the preview.
fn info_height(theme: &Theme) -> f32 {
    theme.name_font.size + theme.meta_font.size + theme.tag_font.size + 14.0
}

fn paint_row(ui: &mut Ui, rect: Rect, row: &Row, theme: &Theme, selected: bool) {
    let painter = ui.painter_at(rect);
    if selected {
        painter.rect_filled(rect, 2.0, theme.selected_fill);
        painter.rect_stroke(rect, 2.0, theme.selected_frame, StrokeKind::Inside);
    } else {
        painter.rect_stroke(rect, 2.0, theme.frame, StrokeKind::Inside);
    }
    if let Some(colour) = row.colour {
        let stripe = Rect::from_min_size(rect.min, vec2(theme.stripe, rect.height()));
        painter.rect_filled(stripe, 0.0, colour);
    }
    let left = rect.left() + theme.stripe + theme.padding;
    let info = Rect::from_min_max(
        egui::pos2(left, rect.top() + theme.padding),
        egui::pos2(
            rect.right() - theme.padding,
            rect.top() + theme.padding + info_height(theme),
        ),
    );
    let name = painter.layout_no_wrap(
        row.name.clone(),
        theme.name_font.clone(),
        if selected {
            theme.selected_name
        } else {
            theme.name
        },
    );
    painter.galley(info.min, name, theme.name);
    let meta = format!(
        "{} · {}/{} · {} bar{}",
        row.key.short_name(),
        row.sig.num,
        row.sig.den,
        row.bars,
        if row.bars == 1 { "" } else { "s" }
    );
    painter.text(
        egui::pos2(info.left(), info.top() + theme.name_font.size + 4.0),
        Align2::LEFT_TOP,
        meta,
        theme.meta_font.clone(),
        theme.meta,
    );
    // Tags as chips under the meta line.
    let mut x = info.left();
    let y = info.top() + theme.name_font.size + theme.meta_font.size + 8.0;
    for tag in &row.tags {
        let galley = painter.layout_no_wrap(tag.clone(), theme.tag_font.clone(), theme.tag);
        let chip = Rect::from_min_size(egui::pos2(x, y), galley.size() + vec2(8.0, 2.0));
        painter.rect_filled(chip, 4.0, theme.tag_fill);
        painter.galley(
            egui::pos2(chip.left() + 4.0, chip.top() + 1.0),
            galley,
            theme.tag,
        );
        x = chip.right() + 4.0;
        if x > info.right() {
            break;
        }
    }
    let preview_rect = Rect::from_min_max(
        egui::pos2(left, info.bottom() + theme.gap),
        egui::pos2(rect.right() - theme.padding, rect.bottom() - theme.padding),
    );
    if preview_rect.width() > 20.0 {
        let props = preview::Props {
            bars: row.preview,
            key: row.key,
            sig: row.sig,
            colour: None,
        };
        preview::paint(&painter, preview_rect, &props, &theme.preview);
    }
}
