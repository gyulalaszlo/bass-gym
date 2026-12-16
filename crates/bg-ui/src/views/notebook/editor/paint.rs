//! Painting the notebook editor: score rows, chord labels, the selection and the trim.

use bg_core::score::{KeySignature, ScoreBar};
use egui::{Align2, Painter, Rect, Stroke, StrokeKind, pos2, vec2};

use super::layout::{self, Slots, handle_x, x_of_tick};
use super::theme::Theme;
use super::{Drag, Props, State};
use crate::widgets::score::{Lead, ScoreView};
use crate::widgets::time_axis::TimeAxis;

#[allow(clippy::too_many_arguments)]
pub fn row(
    painter: &Painter,
    rect: Rect,
    slots: &Slots,
    axis: TimeAxis,
    bars: &[ScoreBar],
    props: &Props,
    state: &State,
    theme: &Theme,
    first_row: bool,
) {
    let data = props.data;
    painter.rect_filled(
        Rect::from_min_max(slots.chords.min, slots.trim.max),
        0.0,
        theme.score.background,
    );
    // Dim what the trim leaves out, including a handle being dragged.
    let (trim_from, trim_to) = state.trim_preview(data).unwrap_or_else(|| data.region());
    let tpb = data.ticks_per_bar().max(1);
    let row_first = bars.first().map_or(0, |b| b.index.max(0) as u32) * tpb;
    let row_end = bars
        .last()
        .map_or(row_first / tpb + 1, |b| b.index.max(0) as u32 + 1)
        * tpb;
    let from_x = if trim_from <= row_first {
        rect.left()
    } else {
        x_of_tick(trim_from, bars, props, axis).unwrap_or(rect.left())
    };
    let to_x = if trim_to >= row_end {
        rect.right()
    } else {
        x_of_tick(trim_to, bars, props, axis).unwrap_or(rect.right())
    };
    let top = slots.chords.top();
    let bottom = slots.trim.bottom();
    let whole = Rect::from_min_max(pos2(rect.left(), top), pos2(rect.right(), bottom));
    if row_end <= trim_from || row_first >= trim_to {
        painter.rect_filled(whole, 0.0, theme.trim_outside);
    } else {
        if from_x > rect.left() {
            painter.rect_filled(
                Rect::from_min_max(pos2(rect.left(), top), pos2(from_x, bottom)),
                0.0,
                theme.trim_outside,
            );
        }
        if to_x < rect.right() {
            painter.rect_filled(
                Rect::from_min_max(pos2(to_x, top), pos2(rect.right(), bottom)),
                0.0,
                theme.trim_outside,
            );
        }
    }

    // Chord labels.
    for (i, mark) in data.chords.iter().enumerate() {
        let Some(x) = x_of_tick(mark.pos, bars, props, axis) else {
            continue;
        };
        if x < rect.left() || x > rect.right() {
            continue;
        }
        let label = mark.chord.label(data.key);
        let selected = state.selected_chord == Some(i);
        painter.text(
            pos2(x + 2.0, slots.chords.center().y),
            Align2::LEFT_CENTER,
            label,
            theme.chord_font.clone(),
            if selected {
                theme.trim_active
            } else {
                theme.chord
            },
        );
        if selected {
            painter.vline(
                x,
                slots.chords.y_range(),
                Stroke::new(1.5, theme.trim_active),
            );
        }
    }

    // Staff.
    let key = KeySignature::of(&data.key);
    let staff_layout = layout::staff_layout(bars, theme);
    ScoreView {
        bars,
        axis,
        layout: staff_layout,
        lead: Some(Lead {
            clef: first_row,
            key: Some(key),
            sig: Some(data.sig),
        }),
        ghosts: &[],
    }
    .paint(painter, slots.staff, &theme.score);

    // The selected note's place.
    if let Some(note) = state.selected_note.and_then(|i| data.notes.get(i))
        && let Some(x) = x_of_tick(note.pos, bars, props, axis)
        && (rect.left()..=rect.right()).contains(&x)
    {
        let band = Rect::from_min_max(
            pos2(x - 5.0, slots.staff.top()),
            pos2(x + 5.0, slots.staff.bottom()),
        );
        painter.rect_stroke(band, 1.0, theme.selected, StrokeKind::Inside);
    }

    // Trim handles.
    let handle = |x: f32, active: bool| {
        let r = Rect::from_center_size(
            pos2(x, slots.trim.center().y),
            vec2(8.0, theme.trim_height * 0.7),
        );
        painter.rect_filled(
            r,
            1.0,
            if active {
                theme.trim_active
            } else {
                theme.trim
            },
        );
    };
    if let Some(x) = handle_x(Drag::From, trim_from, bars, props, axis, slots) {
        handle(x, matches!(state.drag, Some((Drag::From, _))));
    }
    if let Some(x) = handle_x(Drag::To, trim_to, bars, props, axis, slots) {
        handle(x, matches!(state.drag, Some((Drag::To, _))));
    }
    let line = if state.drag.is_some() {
        theme.trim_active
    } else {
        theme.trim
    };
    painter.hline(
        from_x.max(rect.left())..=to_x.min(rect.right()),
        slots.trim.center().y,
        Stroke::new(1.0, line),
    );
}
