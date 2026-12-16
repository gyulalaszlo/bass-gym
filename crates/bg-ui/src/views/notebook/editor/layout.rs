//! Pure row layout of the notebook editor: whole bars per row, with the chord lane above
//! the staff and the trim handles below, like the review's score rows.

use std::ops::Range;

use bg_core::TimeSignature;
use bg_core::harmony::Scale;
use bg_core::score::{self, KeySignature, ScoreBar};
use egui::{Rangef, Rect};

use super::theme::Theme;
use super::{Drag, Grid};
use crate::widgets::score::{StaffLayout, lead_width};
use crate::widgets::time_axis::TimeAxis;

mod xml {
    include!(concat!(env!("OUT_DIR"), "/layouts/editor.rs"));
}

/// The editor row's rects.
pub type Slots = xml::NotebookEditorSlots;

/// How the score's bars are split into rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Rows {
    pub per_row: usize,
    pub ranges: Vec<Range<usize>>,
}

pub fn plan(bars: &[ScoreBar], width: f32, theme: &Theme, key: &Scale) -> Rows {
    let lead = lead_width(theme.spacing, true, Some(KeySignature::of(key)));
    let per_row = score::bars_per_row(bars, (width - lead).max(80.0), theme.spacing);
    Rows {
        per_row,
        ranges: score::rows(bars.len(), per_row),
    }
}

/// The staff layout of `bars`.
pub fn staff_layout(bars: &[ScoreBar], theme: &Theme) -> StaffLayout {
    let (lo, hi) = score::extent(bars);
    StaffLayout {
        spacing: theme.spacing,
        lo,
        hi,
        labels: false,
    }
}

pub fn row_height(bars: &[ScoreBar], theme: &Theme) -> f32 {
    theme.chord_height + staff_layout(bars, theme).height() + theme.trim_height
}

pub fn slots(rect: Rect, bars: &[ScoreBar], theme: &Theme) -> Slots {
    let inputs = xml::NotebookEditorInputs {
        chord_height: theme.chord_height,
        staff_height: staff_layout(bars, theme).height(),
        trim_height: theme.trim_height,
    };
    xml::layout(rect, &inputs)
}

/// The time axis of a row, with the clef and key in the lead at its left.
pub fn axis(rect: Rect, bars: &[ScoreBar], theme: &Theme, key: &Scale, per_row: usize) -> TimeAxis {
    let lead = lead_width(theme.spacing, true, Some(KeySignature::of(key)));
    let (first, last) = match (bars.first(), bars.last()) {
        (Some(a), Some(b)) => (a, b),
        _ => return TimeAxis::new(Rangef::new(rect.left(), rect.right()), 0.0, 1.0),
    };
    // A short last row keeps the scale of the full ones.
    let bar_len = (last.end - first.start) / bars.len().max(1) as f64;
    let row_end = first.start + bar_len * per_row.max(1) as f64;
    TimeAxis::new(
        Rangef::new(rect.left() + lead, rect.right()),
        first.start,
        row_end,
    )
}

/// The tick of a point in a row, relative to the entry's start. Points in the lead or
/// after the last bar clamp to the row's first / last tick.
pub fn tick_at(x: f32, bars: &[ScoreBar], props: &super::Props<'_>, axis: TimeAxis) -> Option<u32> {
    let first = bars.first()?;
    let last = bars.last()?;
    let tpb = props.data.ticks_per_bar().max(1);
    let total = props.data.total_ticks();
    let t = axis.t(x);
    if t < first.start {
        return Some(first.index.max(0) as u32 * tpb);
    }
    if t >= last.end {
        return Some(((last.index.max(0) as u32 + 1) * tpb).min(total));
    }
    let bar = bars.iter().find(|b| b.start <= t && t < b.end)?;
    let sec_per_tick = bar_duration(bar) / tpb as f64;
    let start = bar.index.max(0) as u32 * tpb;
    let within = ((t - bar.start) / sec_per_tick.max(1e-9)).round().max(0.0) as u32;
    Some((start + within).min(total))
}

/// Where a trim handle is drawn and hit in a row. The `To` handle at the last bar's end
/// sits on the axis at that bar's end, even when a short last row leaves empty space
/// after it.
pub fn handle_x(
    side: Drag,
    tick: u32,
    bars: &[ScoreBar],
    props: &super::Props<'_>,
    axis: TimeAxis,
    slots: &Slots,
) -> Option<f32> {
    let first = bars.first()?;
    let last = bars.last()?;
    let tpb = props.data.ticks_per_bar().max(1);
    let row_first = first.index.max(0) as u32 * tpb;
    let row_end = (last.index.max(0) as u32 + 1) * tpb;
    let in_row = if side == Drag::From {
        tick >= row_first && tick < row_end
    } else {
        tick > row_first && tick <= row_end
    };
    if !in_row {
        return None;
    }
    if side == Drag::To && tick >= row_end {
        return Some(axis.x(last.end));
    }
    x_of_tick(tick, bars, props, axis).or_else(|| {
        // The To handle may sit at the row's right edge, just past the last bar.
        (side == Drag::To).then_some(slots.trim.right())
    })
}

pub fn bar_duration(bar: &ScoreBar) -> f64 {
    bar.end - bar.start
}

/// One laid-out row: its vertical span (including the gap below it), the bars it shows
/// and their time axis.
#[derive(Clone, Debug, PartialEq)]
pub struct RowGeom {
    pub rect: Rect,
    pub bars: Range<usize>,
    pub axis: TimeAxis,
}

/// The tick under a pointer, through the row it is over. Above the first row is the first
/// row; below the last is the last. The gaps between rows belong to the row above.
pub fn tick_at_point(
    pos: egui::Pos2,
    rows: &[RowGeom],
    score: &[ScoreBar],
    props: &super::Props<'_>,
) -> Option<u32> {
    let first = rows.first()?;
    let row = rows
        .iter()
        .find(|r| r.rect.top() <= pos.y && pos.y < r.rect.bottom())
        .or_else(|| (pos.y < first.rect.top()).then_some(first))
        .or_else(|| rows.last())?;
    tick_at(pos.x, score.get(row.bars.clone())?, props, row.axis)
}

/// The x of an entry tick in a row, when the tick's bar is in the row.
pub fn x_of_tick(
    tick: u32,
    bars: &[ScoreBar],
    props: &super::Props<'_>,
    axis: TimeAxis,
) -> Option<f32> {
    let tpb = props.data.ticks_per_bar().max(1);
    let index = tick / tpb;
    let bar = bars.iter().find(|b| b.index.max(0) as u32 == index)?;
    let within = tick % tpb;
    let sec_per_tick = bar_duration(bar) / tpb as f64;
    Some(axis.x(bar.start + within as f64 * sec_per_tick))
}

/// The snapped grid step of `tick`.
pub fn snap(tick: u32, grid: Grid, sig: TimeSignature) -> u32 {
    let step = grid.ticks(sig).max(1);
    ((tick + step / 2) / step) * step
}

/// A row's rect at `top`, for tests.
#[cfg(test)]
pub fn rect(width: f32, top: f32, bars: &[ScoreBar], theme: &Theme) -> Rect {
    Rect::from_min_size(
        egui::pos2(0.0, top),
        egui::vec2(width, row_height(bars, theme)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use bg_core::TimeSignature;
    use bg_core::harmony::Scale;
    use bg_core::score::{NoteValue, ScoreEvent, ScoreKind};

    fn bar(index: i64) -> ScoreBar {
        ScoreBar {
            index,
            start: index as f64 * 2.0,
            end: index as f64 * 2.0 + 2.0,
            bpm: 120.0,
            show_bpm: false,
            sig: TimeSignature::default(),
            events: vec![ScoreEvent {
                time: index as f64 * 2.0,
                beat: 0,
                value: NoteValue {
                    denominator: 4,
                    dots: 0,
                },
                tuplet: None,
                kind: ScoreKind::Rest,
            }],
        }
    }

    #[test]
    fn rows_group_whole_bars_in_order() {
        let bars: Vec<_> = (0..5).map(bar).collect();
        let theme = Theme::new(&crate::theme::Tokens::default());
        let plan = plan(&bars, 400.0, &theme, &Scale::default());
        assert!(plan.per_row >= 1);
        assert_eq!(
            plan.ranges
                .iter()
                .flat_map(|r| r.clone())
                .collect::<Vec<_>>(),
            (0..5).collect::<Vec<_>>()
        );
        assert!(plan.ranges.windows(2).all(|w| w[0].end == w[1].start));
    }

    #[test]
    fn handles_sit_after_the_lead_and_ticks_clamp_to_the_row() {
        use super::super::Props;
        use bg_core::notebook::EntryData;
        let data = EntryData {
            bars: 2,
            ..Default::default()
        };
        let key = Scale::default();
        let rendered = data.render_all(key, 120.0, 0.0);
        let chords = EntryData::score_chords(&rendered);
        let score = bg_core::score::build(&bg_core::score::ScoreInput {
            bars: &rendered.bars,
            matcher: &rendered.matcher,
            chords: &chords,
            scale: Some(key),
            a4: 440.0,
            until: f64::INFINITY,
        });
        let props = Props {
            data: &data,
            score: &score,
            rendered: &rendered,
        };
        let theme = Theme::new(&crate::theme::Tokens::default());
        let bars = &score[..1];
        let row = rect(800.0, 0.0, bars, &theme);
        let slots = slots(row, bars, &theme);
        let axis = axis(row, bars, &theme, &key, 1);
        assert_eq!(
            handle_x(Drag::From, 0, bars, &props, axis, &slots),
            Some(axis.x(bars[0].start))
        );
        assert_eq!(
            handle_x(Drag::To, 3840, bars, &props, axis, &slots),
            Some(axis.x(bars[0].end))
        );
        assert_eq!(tick_at(row.left(), bars, &props, axis), Some(0));
        assert_eq!(tick_at(row.right() + 10.0, bars, &props, axis), Some(3840));
    }

    #[test]
    fn a_pointer_maps_through_the_row_it_is_over() {
        use super::super::Props;
        use bg_core::notebook::EntryData;
        let data = EntryData {
            bars: 3,
            ..Default::default()
        };
        let key = Scale::default();
        let rendered = data.render_all(key, 120.0, 0.0);
        let chords = EntryData::score_chords(&rendered);
        let score = bg_core::score::build(&bg_core::score::ScoreInput {
            bars: &rendered.bars,
            matcher: &rendered.matcher,
            chords: &chords,
            scale: Some(key),
            a4: 440.0,
            until: f64::INFINITY,
        });
        let props = Props {
            data: &data,
            score: &score,
            rendered: &rendered,
        };
        let theme = Theme::new(&crate::theme::Tokens::default());
        let mut rows = Vec::new();
        for i in 0..3usize {
            let bars = &score[i..=i];
            let visual =
                Rect::from_min_size(egui::pos2(0.0, i as f32 * 100.0), egui::vec2(800.0, 90.0));
            let axis = axis(visual, bars, &theme, &key, 1);
            rows.push(RowGeom {
                rect: Rect::from_min_size(
                    egui::pos2(0.0, i as f32 * 100.0),
                    egui::vec2(800.0, 100.0),
                ),
                bars: i..i + 1,
                axis,
            });
        }
        // Row 2's middle: one bar plus half a bar.
        let x2 = rows[1].axis.x(score[1].start + 1.0);
        assert_eq!(
            tick_at_point(egui::pos2(x2, 150.0), &rows, &score, &props),
            Some(5760)
        );
        // The gap under row 1 belongs to row 1.
        let x1 = rows[0].axis.x(score[0].start + 1.0);
        assert_eq!(
            tick_at_point(egui::pos2(x1, 95.0), &rows, &score, &props),
            Some(1920)
        );
        // Above and below all rows clamp to the first and last.
        let x0 = rows[0].axis.x(score[0].start);
        assert_eq!(
            tick_at_point(egui::pos2(x0, -10.0), &rows, &score, &props),
            Some(0)
        );
        let x_last_end = rows[2].rect.right() + 10.0;
        assert_eq!(
            tick_at_point(egui::pos2(x_last_end, 400.0), &rows, &score, &props),
            Some(11520)
        );
    }

    #[test]
    fn snapping_rounds_to_the_grid() {
        let sig = TimeSignature::default();
        assert_eq!(snap(0, Grid::Quarter, sig), 0);
        assert_eq!(snap(400, Grid::Quarter, sig), 0);
        assert_eq!(snap(500, Grid::Quarter, sig), 960);
        assert_eq!(snap(1000, Grid::Eighth, sig), 960);
        assert_eq!(snap(970, Grid::Eighth, sig), 960);
    }
}
