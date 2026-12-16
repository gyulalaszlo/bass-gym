//! Interaction tests: click a note in the editor, then press Delete.

use std::cell::RefCell;

use bg_core::harmony::{Mode, Scale};
use bg_core::notebook::{EntryData, EntryNote, Rendered};
use bg_core::score::{self, ScoreInput};
use egui::{Event, Key, Modifiers, pos2};

use super::layout;
use super::*;
use crate::kit::{Emit, Rig};
use crate::theme::Tokens;

const C: Scale = Scale {
    root: 0,
    mode: Mode::Ionian,
};

fn entry() -> EntryData {
    EntryData {
        key: C,
        tempo: 120.0,
        bars: 1,
        notes: vec![EntryNote {
            pos: 0,
            len: 960,
            midi: Some(40),
            accent: false,
        }],
        ..Default::default()
    }
}

#[test]
fn clicking_a_note_then_delete_removes_it() {
    let data = entry();
    let rendered: Rendered = data.render_all(C, 120.0, 0.0);
    let chords = EntryData::score_chords(&rendered);
    let score = score::build(&ScoreInput {
        bars: &rendered.bars,
        matcher: &rendered.matcher,
        chords: &chords,
        scale: Some(C),
        a4: 440.0,
        until: f64::INFINITY,
    });
    let theme = Theme::new(&Tokens::default());
    let state = RefCell::new(State::default());
    let emissions = RefCell::new(Vec::new());
    let mut ui_fn = |ui: &mut egui::Ui| {
        let props = Props {
            data: &data,
            score: &score,
            rendered: &rendered,
        };
        let mut msgs = Emit::new();
        Editor::view(&*state.borrow(), &props, &theme, ui, &mut msgs);
        let mut out = Emit::new();
        for m in msgs {
            let mut s = state.borrow_mut();
            Editor::update(&mut s, &props, m, &mut out);
        }
        emissions.borrow_mut().extend(out);
    };
    let mut rig = Rig::new();
    crate::theme::apply(&rig.ctx, &crate::theme::ThemePrefs::default());
    rig.frame(Vec::new(), &mut ui_fn);

    // The first row starts below the controls, at x = 0 in the test's UI.
    let top = theme.controls_height + theme.row_gap;
    let per_row = layout::plan(&score, 800.0, &theme, &C).per_row;
    let row = layout::rect(800.0, top, &score, &theme);
    let slots = layout::slots(row, &score, &theme);
    let axis = layout::axis(row, &score, &theme, &C, per_row);
    let note_x = axis.x(score[0].start);
    rig.click(pos2(note_x + 1.0, slots.staff.center().y), &mut ui_fn);
    assert_eq!(state.borrow().selected_note, Some(0));

    rig.frame(
        vec![Event::Key {
            key: Key::Delete,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        &mut ui_fn,
    );
    assert!(
        emissions
            .borrow()
            .iter()
            .any(|e| matches!(e, Emission::Edit(Edit::Delete(0)))),
        "the delete edit was emitted"
    );
}

#[test]
fn dragging_the_trim_end_keeps_the_entry_visible() {
    let data = entry();
    let rendered: Rendered = data.render_all(C, 120.0, 0.0);
    let chords = EntryData::score_chords(&rendered);
    let score = score::build(&ScoreInput {
        bars: &rendered.bars,
        matcher: &rendered.matcher,
        chords: &chords,
        scale: Some(C),
        a4: 440.0,
        until: f64::INFINITY,
    });
    let theme = Theme::new(&Tokens::default());
    let state = RefCell::new(State::default());
    let emissions = RefCell::new(Vec::new());
    let mut ui_fn = |ui: &mut egui::Ui| {
        let props = Props {
            data: &data,
            score: &score,
            rendered: &rendered,
        };
        let mut msgs = Emit::new();
        Editor::view(&*state.borrow(), &props, &theme, ui, &mut msgs);
        let mut out = Emit::new();
        for m in msgs {
            let mut s = state.borrow_mut();
            Editor::update(&mut s, &props, m, &mut out);
        }
        emissions.borrow_mut().extend(out);
    };
    let mut rig = Rig::new();
    crate::theme::apply(&rig.ctx, &crate::theme::ThemePrefs::default());
    rig.frame(Vec::new(), &mut ui_fn);

    let top = theme.controls_height + theme.row_gap;
    let per_row = layout::plan(&score, 800.0, &theme, &C).per_row;
    let row = layout::rect(800.0, top, &score, &theme);
    let slots = layout::slots(row, &score, &theme);
    let axis = layout::axis(row, &score, &theme, &C, per_row);
    let props = Props {
        data: &data,
        score: &score,
        rendered: &rendered,
    };
    let handle = layout::handle_x(Drag::To, data.total_ticks(), &score, &props, axis, &slots)
        .expect("the end handle is in the row");
    let from = pos2(handle, slots.trim.center().y);
    let to = pos2(axis.x(score[0].start + 0.6), slots.trim.center().y);
    rig.drag(from, to, &mut ui_fn);

    let edits: Vec<_> = emissions
        .borrow()
        .iter()
        .filter_map(|e| match e {
            Emission::Edit(Edit::Trim(trim)) => Some(*trim),
            _ => None,
        })
        .collect();
    assert_eq!(edits.len(), 1, "one trim edit when the drag ends");
    let trim = edits[0].expect("a drag never clears the trim");
    assert!(trim.1 >= trim.0 + 960, "{trim:?} keeps a grid step");
    let mut after = data.clone();
    bg_core::notebook::apply(&mut after, Edit::Trim(edits[0]));
    assert_eq!(
        after.render_all(C, 120.0, 0.0).bars.len(),
        rendered.bars.len(),
        "the editor still shows every bar"
    );
}

/// The theme used by the multi-row drag test: wide bars force one bar per row.
fn tall_theme() -> Theme {
    let mut theme = Theme::new(&Tokens::default());
    theme.spacing = 40.0;
    theme
}

fn entry3() -> EntryData {
    EntryData {
        key: C,
        tempo: 120.0,
        bars: 3,
        notes: [0, 3840, 7680]
            .into_iter()
            .map(|pos| EntryNote {
                pos,
                len: 480,
                midi: Some(40),
                accent: false,
            })
            .collect(),
        ..Default::default()
    }
}

fn row_rects(score: &[bg_core::score::ScoreBar], theme: &Theme) -> Vec<egui::Rect> {
    let top = theme.controls_height + theme.row_gap;
    let h = layout::row_height(&score[..1], theme);
    (0..score.len())
        .map(|i| {
            layout::rect(
                800.0,
                top + i as f32 * (h + theme.row_gap),
                &score[i..=i],
                theme,
            )
        })
        .collect()
}

fn drag_start_handle(
    data: &EntryData,
    theme: &Theme,
    from_row: usize,
    to_row: usize,
) -> Vec<Option<(u32, u32)>> {
    let rendered = data.render_all(C, 120.0, 0.0);
    let chords = EntryData::score_chords(&rendered);
    let score = score::build(&ScoreInput {
        bars: &rendered.bars,
        matcher: &rendered.matcher,
        chords: &chords,
        scale: Some(C),
        a4: 440.0,
        until: f64::INFINITY,
    });
    let plan = layout::plan(&score, 800.0, theme, &C);
    assert_eq!(plan.per_row, 1, "this test needs one bar per row");
    let rects = row_rects(&score, theme);
    let slots: Vec<_> = rects
        .iter()
        .enumerate()
        .map(|(i, r)| layout::slots(*r, &score[i..=i], theme))
        .collect();
    let axes: Vec<_> = rects
        .iter()
        .enumerate()
        .map(|(i, r)| layout::axis(*r, &score[i..=i], theme, &C, plan.per_row))
        .collect();
    let props = Props {
        data,
        score: &score,
        rendered: &rendered,
    };
    let from_x = layout::handle_x(
        Drag::From,
        data.region().0,
        &score[from_row..=from_row],
        &props,
        axes[from_row],
        &slots[from_row],
    )
    .expect("the start handle is drawn");
    let from = pos2(from_x, slots[from_row].trim.center().y);
    let to = pos2(
        axes[to_row].x(score[to_row].start + 1.0),
        slots[to_row].trim.center().y,
    );
    let state = RefCell::new(State::default());
    let emissions = RefCell::new(Vec::new());
    let mut ui_fn = |ui: &mut egui::Ui| {
        let props = Props {
            data,
            score: &score,
            rendered: &rendered,
        };
        let mut msgs = Emit::new();
        Editor::view(&*state.borrow(), &props, theme, ui, &mut msgs);
        let mut out = Emit::new();
        for m in msgs {
            let mut s = state.borrow_mut();
            Editor::update(&mut s, &props, m, &mut out);
        }
        emissions.borrow_mut().extend(out);
    };
    let mut rig = Rig::with_size(800.0, 1400.0);
    crate::theme::apply(&rig.ctx, &crate::theme::ThemePrefs::default());
    rig.frame(Vec::new(), &mut ui_fn);
    rig.drag(from, to, &mut ui_fn);
    emissions
        .borrow()
        .iter()
        .filter_map(|e| match e {
            Emission::Edit(Edit::Trim(trim)) => Some(*trim),
            _ => None,
        })
        .collect()
}

#[test]
fn trim_handles_cross_rows() {
    let theme = tall_theme();
    let data = entry3();
    // Row 1 → row 2, half way into bar 2.
    let trims = drag_start_handle(&data, &theme, 0, 1);
    assert_eq!(trims.len(), 1);
    let trim = trims[0].expect("a drag never clears the trim");
    assert!((trim.0 as i64 - 5760).abs() <= 960, "{trim:?}");
    assert_eq!(trim.1, data.total_ticks());
    let mut after = data.clone();
    bg_core::notebook::apply(&mut after, Edit::Trim(trims[0]));
    assert_eq!(after.render_all(C, 120.0, 0.0).bars.len(), 3);

    // Row 2 → row 1, half way into bar 1.
    let trims = drag_start_handle(&after, &theme, 1, 0);
    assert_eq!(trims.len(), 1);
    let trim = trims[0].expect("a drag never clears the trim");
    assert!((trim.0 as i64 - 1920).abs() <= 960, "{trim:?}");
    let mut back = after.clone();
    bg_core::notebook::apply(&mut back, Edit::Trim(trims[0]));
    assert_eq!(back.region().0, trim.0);
}

#[test]
fn dragging_the_trim_start_moves_the_start_handle() {
    let mut data = entry();
    data.bars = 2;
    let rendered: Rendered = data.render_all(C, 120.0, 0.0);
    let chords = EntryData::score_chords(&rendered);
    let score = score::build(&ScoreInput {
        bars: &rendered.bars,
        matcher: &rendered.matcher,
        chords: &chords,
        scale: Some(C),
        a4: 440.0,
        until: f64::INFINITY,
    });
    let theme = Theme::new(&Tokens::default());
    let state = RefCell::new(State::default());
    let emissions = RefCell::new(Vec::new());
    let mut ui_fn = |ui: &mut egui::Ui| {
        let props = Props {
            data: &data,
            score: &score,
            rendered: &rendered,
        };
        let mut msgs = Emit::new();
        Editor::view(&*state.borrow(), &props, &theme, ui, &mut msgs);
        let mut out = Emit::new();
        for m in msgs {
            let mut s = state.borrow_mut();
            Editor::update(&mut s, &props, m, &mut out);
        }
        emissions.borrow_mut().extend(out);
    };
    let mut rig = Rig::new();
    crate::theme::apply(&rig.ctx, &crate::theme::ThemePrefs::default());
    rig.frame(Vec::new(), &mut ui_fn);

    let top = theme.controls_height + theme.row_gap;
    let plan = layout::plan(&score, 800.0, &theme, &C);
    let bars = &score[plan.ranges[0].clone()];
    let row = layout::rect(800.0, top, bars, &theme);
    let slots = layout::slots(row, bars, &theme);
    let axis = layout::axis(row, bars, &theme, &C, plan.per_row);
    let props = Props {
        data: &data,
        score: &score,
        rendered: &rendered,
    };
    let from = pos2(
        layout::handle_x(Drag::From, 0, bars, &props, axis, &slots)
            .expect("the start handle is after the lead"),
        slots.trim.center().y,
    );
    let to = pos2(axis.x(bars[0].end), slots.trim.center().y);
    rig.drag(from, to, &mut ui_fn);

    let edits: Vec<_> = emissions
        .borrow()
        .iter()
        .filter_map(|e| match e {
            Emission::Edit(Edit::Trim(trim)) => Some(*trim),
            _ => None,
        })
        .collect();
    assert_eq!(edits.len(), 1, "one trim edit when the drag ends");
    let trim = edits[0].expect("a drag never clears the trim");
    assert!(
        (trim.0 as i64 - 3840).abs() <= 960,
        "the start moved one bar in: {trim:?}"
    );
    assert_eq!(trim.1, data.total_ticks(), "the end stayed put");
    let mut after = data.clone();
    bg_core::notebook::apply(&mut after, Edit::Trim(edits[0]));
    assert_eq!(after.render_all(C, 120.0, 0.0).bars.len(), 2);
}
