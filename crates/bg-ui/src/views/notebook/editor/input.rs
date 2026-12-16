//! Reading clicks and keys in the notebook editor into messages.

use bg_core::score::ScoreBar;
use egui::{Key, Rect, Sense, Ui, pos2, vec2};

use super::layout::{self, Slots, x_of_tick};
use super::theme::Theme;
use super::{Drag, Msg, Props};
use crate::kit::Emit;
use crate::widgets::time_axis::TimeAxis;

/// How close a click must be to a note to select it, in points.
const NOTE_REACH: f32 = 12.0;

/// The editor's shortcuts, unless a text field has the keyboard.
pub fn keys(ui: &Ui, msg: &mut Emit<Msg>) {
    if ui.ctx().egui_wants_keyboard_input() {
        return;
    }
    ui.input(|i| {
        if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
            msg.send(Msg::Delete);
        }
        if i.key_pressed(Key::ArrowLeft) {
            msg.send(Msg::Move(-1));
        }
        if i.key_pressed(Key::ArrowRight) {
            msg.send(Msg::Move(1));
        }
        let octave = if i.modifiers.shift { 12 } else { 1 };
        if i.key_pressed(Key::ArrowUp) {
            msg.send(Msg::Pitch(octave));
        }
        if i.key_pressed(Key::ArrowDown) {
            msg.send(Msg::Pitch(-octave));
        }
        if i.key_pressed(Key::OpenBracket) {
            msg.send(Msg::Length(-1));
        }
        if i.key_pressed(Key::CloseBracket) {
            msg.send(Msg::Length(1));
        }
        if i.key_pressed(Key::A) {
            msg.send(Msg::Accent);
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub fn row(
    ui: &mut Ui,
    response: &egui::Response,
    props: &Props,
    theme: &Theme,
    slots: &Slots,
    axis: TimeAxis,
    bars: &[ScoreBar],
    msg: &mut Emit<Msg>,
) -> Option<egui::Pos2> {
    // Trim handles, dragged along the grid.
    let (from, to) = props.data.region();
    let mut dragged = None;
    for (side, tick) in [(Drag::From, from), (Drag::To, to)] {
        let Some(x) = layout::handle_x(side, tick, bars, props, axis, slots) else {
            continue;
        };
        let rect = Rect::from_center_size(
            pos2(x, slots.trim.center().y),
            vec2(14.0, theme.trim_height),
        );
        let id = ui.id().with(match side {
            Drag::From => "trim_from",
            Drag::To => "trim_to",
        });
        let handle = ui.interact(rect, id, Sense::drag());
        if handle.drag_started() {
            msg.send(Msg::BeginDrag(side));
        }
        if handle.dragged()
            && let Some(pos) = handle.interact_pointer_pos()
        {
            dragged = Some(pos);
        }
        if handle.drag_stopped() {
            msg.send(Msg::EndDrag);
        }
    }
    if let Some(pos) = response
        .interact_pointer_pos()
        .filter(|_| response.clicked())
    {
        if slots.chords.contains(pos) {
            if let Some(tick) = layout::tick_at(pos.x, bars, props, axis) {
                msg.send(Msg::ClickChord(tick));
            }
        } else if slots.staff.contains(pos) {
            let mut best: Option<(f32, usize)> = None;
            for (i, note) in props.data.notes.iter().enumerate() {
                let Some(x) = x_of_tick(note.pos, bars, props, axis) else {
                    continue;
                };
                let distance = (x - pos.x).abs();
                if distance <= NOTE_REACH && best.is_none_or(|(d, _)| distance < d) {
                    best = Some((distance, i));
                }
            }
            msg.send(Msg::SelectNote(best.map(|(_, i)| i)));
        }
    }
    dragged
}
