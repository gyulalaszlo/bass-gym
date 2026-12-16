//! The notebook's score editor: the entry's bars with a chord lane and trim handles, a
//! selection, and keyboard / button edits. A tier-2 component.

mod input;
mod layout;
mod paint;
mod theme;
mod update;

#[cfg(test)]
mod tests;

pub use theme::Theme;

use bg_core::TimeSignature;
use bg_core::notebook::{Edit, EntryData, Rendered};
use bg_core::score::ScoreBar;
use egui::{Sense, Ui, vec2};

use crate::kit::{Component, Emit};
use crate::widgets::button::button;
use crate::widgets::controls::text_field;

pub struct Editor;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grid {
    #[default]
    Quarter,
    Eighth,
    Sixteenth,
    EighthTriplet,
    SixteenthTriplet,
}

impl Grid {
    pub const ALL: [Grid; 5] = [
        Self::Quarter,
        Self::Eighth,
        Self::Sixteenth,
        Self::EighthTriplet,
        Self::SixteenthTriplet,
    ];

    pub fn ticks(self, sig: TimeSignature) -> u32 {
        let beat = sig.ticks_per_beat().max(6);
        match self {
            Self::Quarter => beat,
            Self::Eighth => beat / 2,
            Self::Sixteenth => beat / 4,
            Self::EighthTriplet => beat / 3,
            Self::SixteenthTriplet => beat / 6,
        }
        .max(1)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Quarter => "1/4",
            Self::Eighth => "1/8",
            Self::Sixteenth => "1/16",
            Self::EighthTriplet => "1/8 triplet",
            Self::SixteenthTriplet => "1/16 triplet",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    From,
    To,
}

#[derive(Default)]
pub struct State {
    pub selected_note: Option<usize>,
    pub selected_chord: Option<usize>,
    pub grid: Grid,
    pub chord_text: String,
    pub chord_error: Option<String>,
    /// The handle being dragged and its pending tick.
    pub drag: Option<(Drag, u32)>,
}

impl State {
    /// The trim to show, including a handle being dragged. A drag never collapses to an
    /// empty range: it keeps at least one grid step.
    pub(crate) fn trim_preview(&self, data: &EntryData) -> Option<(u32, u32)> {
        let (from, to) = data.region();
        let Some((side, tick)) = self.drag else {
            return Some((from, to));
        };
        let step = self.grid.ticks(data.sig).max(1);
        let total = data.total_ticks().max(step);
        let mut start = from.min(total.saturating_sub(step));
        let mut end = to.clamp(start.saturating_add(step), total);
        match side {
            Drag::From => {
                start = tick
                    .min(end.saturating_sub(step))
                    .min(total.saturating_sub(step));
            }
            Drag::To => end = tick.max(start.saturating_add(step)).min(total),
        }
        if end <= start {
            end = (start + step).min(total);
        }
        if end <= start {
            start = end.saturating_sub(step);
        }
        Some((start, end))
    }
}

pub struct Props<'a> {
    pub data: &'a EntryData,
    pub score: &'a [ScoreBar],
    pub rendered: &'a Rendered,
}

pub enum Msg {
    SelectNote(Option<usize>),
    SelectChord(Option<usize>),
    Delete,
    /// Move by grid steps.
    Move(i8),
    Pitch(i8),
    /// Change the length by grid steps.
    Length(i8),
    Accent,
    Grid(Grid),
    ClickChord(u32),
    RemoveChord,
    ChordText(String),
    BeginDrag(Drag),
    DragTo(u32),
    EndDrag,
    ResetTrim,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Emission {
    Edit(Edit),
}

impl Component for Editor {
    type State = State;
    type Props<'a> = Props<'a>;
    type Theme = Theme;
    type Msg = Msg;
    type Emission = Emission;

    fn view(state: &State, props: &Props, theme: &Theme, ui: &mut Ui, msg: &mut Emit<Msg>) {
        input::keys(ui, msg);
        let width = ui.available_width();
        let (controls_rect, _) =
            ui.allocate_exact_size(vec2(width, theme.controls_height), Sense::hover());
        ui.scope_builder(egui::UiBuilder::new().max_rect(controls_rect), |ui| {
            controls(state, theme, ui, msg);
        });
        ui.add_space(theme.row_gap);
        let plan = layout::plan(props.score, width, theme, &props.data.key);
        let mut rows = Vec::new();
        let mut drag_pos = None;
        for range in plan.ranges {
            let bars = &props.score[range.clone()];
            let (rect, response) = ui.allocate_exact_size(
                vec2(width, layout::row_height(bars, theme)),
                Sense::click_and_drag(),
            );
            ui.add_space(theme.row_gap);
            let slots = layout::slots(rect, bars, theme);
            let axis = layout::axis(rect, bars, theme, &props.data.key, plan.per_row);
            rows.push(layout::RowGeom {
                rect: egui::Rect::from_min_max(
                    rect.min,
                    egui::pos2(rect.right(), rect.bottom() + theme.row_gap),
                ),
                bars: range,
                axis,
            });
            // Register the handles even for a culled row, so a drag isn't lost when its
            // row scrolls out of view.
            if let Some(pos) = input::row(ui, &response, props, theme, &slots, axis, bars, msg)
                && drag_pos.is_none()
            {
                drag_pos = Some(pos);
            }
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let first = bars.first().is_some_and(|b| b.index == 0);
            paint::row(
                &ui.painter_at(rect),
                rect,
                &slots,
                axis,
                bars,
                props,
                state,
                theme,
                first,
            );
        }
        if let Some(pos) = drag_pos
            && let Some(tick) = layout::tick_at_point(pos, &rows, props.score, props)
        {
            msg.send(Msg::DragTo(tick));
        }
    }

    fn update(state: &mut State, props: &Props, msg: Msg, out: &mut Emit<Emission>) {
        update::update(state, props, msg, out);
    }
}

fn controls(state: &State, theme: &Theme, ui: &mut Ui, msg: &mut Emit<Msg>) {
    ui.horizontal(|ui| {
        ui.add_enabled_ui(state.selected_note.is_some(), |ui| {
            if ui.add(button("Delete")).clicked() {
                msg.send(Msg::Delete);
            }
            if ui.add(button("←")).on_hover_text("Earlier").clicked() {
                msg.send(Msg::Move(-1));
            }
            if ui.add(button("→")).on_hover_text("Later").clicked() {
                msg.send(Msg::Move(1));
            }
            if ui
                .add(button("↑"))
                .on_hover_text("Up a semitone (Shift: an octave)")
                .clicked()
            {
                msg.send(Msg::Pitch(1));
            }
            if ui
                .add(button("↓"))
                .on_hover_text("Down a semitone (Shift: an octave)")
                .clicked()
            {
                msg.send(Msg::Pitch(-1));
            }
            if ui.add(button("[")).on_hover_text("Shorter").clicked() {
                msg.send(Msg::Length(-1));
            }
            if ui.add(button("]")).on_hover_text("Longer").clicked() {
                msg.send(Msg::Length(1));
            }
            if ui.add(button("A")).on_hover_text("Accent").clicked() {
                msg.send(Msg::Accent);
            }
        });
        egui::ComboBox::from_id_salt("notebook_grid")
            .selected_text(state.grid.label())
            .show_ui(ui, |ui| {
                for grid in Grid::ALL {
                    if ui
                        .selectable_label(state.grid == grid, grid.label())
                        .clicked()
                    {
                        msg.send(Msg::Grid(grid));
                    }
                }
            });
        if ui
            .add(button("Reset trim"))
            .on_hover_text("Play the whole entry again")
            .clicked()
        {
            msg.send(Msg::ResetTrim);
        }
        if state.selected_chord.is_some() {
            ui.label("Chord");
            let mut text = state.chord_text.clone();
            if ui.add(text_field(&mut text).width(100.0)).changed() {
                msg.send(Msg::ChordText(text));
            }
            if ui.add(button("Remove")).clicked() {
                msg.send(Msg::RemoveChord);
            }
        }
    });
    if let Some(error) = &state.chord_error {
        ui.label(egui::RichText::new(error).small().color(theme.error));
    }
}
