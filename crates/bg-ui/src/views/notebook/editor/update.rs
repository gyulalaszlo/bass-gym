//! Pure state changes of the notebook editor: messages in, notebook edits out.

use bg_core::harmony::{ChordSpec, parse_progression};

use super::layout::snap;
use super::{Drag, Emission, Msg, Props, State};
use crate::kit::Emit;

pub fn update(state: &mut State, props: &Props, msg: Msg, out: &mut Emit<Emission>) {
    let data = props.data;
    match msg {
        Msg::SelectNote(note) => state.selected_note = note,
        Msg::SelectChord(chord) => {
            state.selected_chord = chord;
            state.chord_text = chord
                .and_then(|i| data.chords.get(i))
                .map(|m| m.chord.label(data.key))
                .unwrap_or_default();
            state.chord_error = None;
        }
        Msg::Grid(grid) => state.grid = grid,
        Msg::Delete => {
            if let Some(note) = state.selected_note {
                out.send(Emission::Edit(bg_core::notebook::Edit::Delete(note)));
            }
        }
        Msg::Move(steps) => {
            if let Some(note) = state.selected_note
                && let Some(n) = data.notes.get(note)
            {
                let step = state.grid.ticks(data.sig);
                let to = (n.pos as i64 + steps as i64 * step as i64)
                    .clamp(0, data.total_ticks().saturating_sub(1) as i64)
                    as u32;
                out.send(Emission::Edit(bg_core::notebook::Edit::Move {
                    note,
                    to_tick: to,
                }));
            }
        }
        Msg::Pitch(semitones) => {
            if let Some(note) = state.selected_note {
                out.send(Emission::Edit(bg_core::notebook::Edit::Pitch {
                    note,
                    semitones,
                }));
            }
        }
        Msg::Length(steps) => {
            if let Some(note) = state.selected_note
                && let Some(n) = data.notes.get(note)
            {
                let step = state.grid.ticks(data.sig);
                let ticks = (n.len as i64 + steps as i64 * step as i64).max(1) as u32;
                out.send(Emission::Edit(bg_core::notebook::Edit::Length {
                    note,
                    ticks,
                }));
            }
        }
        Msg::Accent => {
            if let Some(note) = state.selected_note {
                out.send(Emission::Edit(bg_core::notebook::Edit::Accent(note)));
            }
        }
        Msg::ClickChord(tick) => {
            let tick = snap(tick, state.grid, data.sig).min(data.total_ticks().saturating_sub(1));
            if let Some(i) = data.chords.iter().position(|m| m.pos == tick) {
                state.selected_chord = Some(i);
                state.chord_text = data.chords[i].chord.label(data.key);
                state.chord_error = None;
            } else {
                let spec = ChordSpec::default();
                let at = data
                    .chords
                    .iter()
                    .position(|m| m.pos > tick)
                    .unwrap_or(data.chords.len());
                out.send(Emission::Edit(bg_core::notebook::Edit::SetChord {
                    pos: tick,
                    chord: Some(spec),
                }));
                state.selected_chord = Some(at);
                state.chord_text = spec.label(data.key);
                state.chord_error = None;
            }
        }
        Msg::RemoveChord => {
            if let Some(i) = state.selected_chord
                && let Some(mark) = data.chords.get(i)
            {
                out.send(Emission::Edit(bg_core::notebook::Edit::SetChord {
                    pos: mark.pos,
                    chord: None,
                }));
            }
            state.selected_chord = None;
            state.chord_text.clear();
            state.chord_error = None;
        }
        Msg::ChordText(text) => {
            state.chord_text = text;
            let Some(i) = state.selected_chord else {
                return;
            };
            let Some(mark) = data.chords.get(i) else {
                return;
            };
            if state.chord_text.trim().is_empty() {
                state.chord_error = None;
                out.send(Emission::Edit(bg_core::notebook::Edit::SetChord {
                    pos: mark.pos,
                    chord: None,
                }));
                return;
            }
            match parse_progression(&state.chord_text, &data.key) {
                Ok(specs) if specs.len() == 1 => {
                    state.chord_error = None;
                    out.send(Emission::Edit(bg_core::notebook::Edit::SetChord {
                        pos: mark.pos,
                        chord: Some(specs[0]),
                    }));
                }
                Ok(_) => state.chord_error = Some("One chord at a time".into()),
                Err(e) => state.chord_error = Some(e.to_string()),
            }
        }
        Msg::BeginDrag(side) => {
            let (from, to) = data.region();
            state.drag = Some((side, if side == Drag::From { from } else { to }));
        }
        Msg::DragTo(tick) => {
            if let Some((side, _)) = state.drag {
                state.drag = Some((side, snap(tick, state.grid, data.sig)));
            }
        }
        Msg::EndDrag => {
            if state.drag.is_some() {
                let trim = state.trim_preview(data);
                state.drag = None;
                if let Some((from, to)) = trim {
                    out.send(Emission::Edit(bg_core::notebook::Edit::Trim(Some((
                        from, to,
                    )))));
                }
            }
        }
        Msg::ResetTrim => out.send(Emission::Edit(bg_core::notebook::Edit::Trim(None))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bg_core::harmony::Scale;
    use bg_core::notebook::{EntryData, EntryNote, Rendered};
    use bg_core::{Matcher, TimeSignature};

    const C: Scale = Scale {
        root: 0,
        mode: bg_core::harmony::Mode::Ionian,
    };

    fn empty_rendered() -> Rendered {
        Rendered {
            bars: Vec::new(),
            matcher: Matcher::default(),
            chords: Vec::new(),
        }
    }

    fn props<'a>(data: &'a EntryData, rendered: &'a Rendered) -> Props<'a> {
        // The props only borrow their score and render for painting; update reads `data`.
        Props {
            data,
            score: &[],
            rendered,
        }
    }

    fn data() -> EntryData {
        EntryData {
            key: C,
            sig: TimeSignature::default(),
            bars: 1,
            notes: vec![
                EntryNote {
                    pos: 0,
                    len: 960,
                    midi: Some(40),
                    accent: false,
                },
                EntryNote {
                    pos: 960,
                    len: 480,
                    midi: Some(43),
                    accent: false,
                },
            ],
            ..Default::default()
        }
    }

    fn send(state: &mut State, props: &Props, msg: Msg) -> Vec<Emission> {
        let mut out = Emit::new();
        update(state, props, msg, &mut out);
        out.into_vec()
    }

    #[test]
    fn keys_become_edits_on_the_grid() {
        let data = data();
        let rendered = empty_rendered();
        let p = props(&data, &rendered);
        let mut s = State::default();
        s.selected_note = Some(0);
        s.grid = super::super::Grid::Eighth;
        assert!(matches!(
            send(&mut s, &p, Msg::Move(1)).as_slice(),
            [Emission::Edit(bg_core::notebook::Edit::Move {
                to_tick: 480,
                ..
            })]
        ));
        assert!(matches!(
            send(&mut s, &p, Msg::Pitch(2)).as_slice(),
            [Emission::Edit(bg_core::notebook::Edit::Pitch {
                semitones: 2,
                ..
            })]
        ));
        assert!(matches!(
            send(&mut s, &p, Msg::Length(1)).as_slice(),
            [Emission::Edit(bg_core::notebook::Edit::Length {
                ticks: 1440,
                ..
            })]
        ));
        assert!(matches!(
            send(&mut s, &p, Msg::Accent).as_slice(),
            [Emission::Edit(bg_core::notebook::Edit::Accent(0))]
        ));
        assert!(matches!(
            send(&mut s, &p, Msg::Delete).as_slice(),
            [Emission::Edit(bg_core::notebook::Edit::Delete(0))]
        ));
    }

    #[test]
    fn chords_are_placed_typed_and_removed() {
        let data = data();
        let rendered = empty_rendered();
        let p = props(&data, &rendered);
        let mut s = State::default();
        assert!(matches!(
            send(&mut s, &p, Msg::ClickChord(1000)).as_slice(),
            [Emission::Edit(bg_core::notebook::Edit::SetChord {
                pos: 960,
                ..
            })]
        ));
        assert_eq!(s.chord_text, "I");
        send(&mut s, &p, Msg::ChordText("IVdom7".into()));
        assert_eq!(s.chord_error, None);
        // With no chord in the data the update can't target it, so place it first.
        let mut d = data.clone();
        d.chords = vec![bg_core::notebook::ChordMark {
            pos: 960,
            chord: ChordSpec::default(),
        }];
        let rendered = empty_rendered();
        let p = props(&d, &rendered);
        let mut s = State::default();
        send(&mut s, &p, Msg::SelectChord(Some(0)));
        assert!(matches!(
            send(&mut s, &p, Msg::ChordText("bVII".into())).as_slice(),
            [Emission::Edit(bg_core::notebook::Edit::SetChord {
                pos: 960,
                chord: Some(_)
            })]
        ));
        assert!(matches!(
            send(&mut s, &p, Msg::RemoveChord).as_slice(),
            [Emission::Edit(bg_core::notebook::Edit::SetChord {
                chord: None,
                ..
            })]
        ));
    }

    #[test]
    fn trim_drags_emit_one_edit_on_release_and_never_invert() {
        let data = data();
        let rendered = empty_rendered();
        let p = props(&data, &rendered);
        let mut s = State::default();
        assert!(send(&mut s, &p, Msg::BeginDrag(Drag::From)).is_empty());
        assert!(send(&mut s, &p, Msg::DragTo(1000)).is_empty());
        assert!(send(&mut s, &p, Msg::DragTo(2000)).is_empty());
        assert!(matches!(
            send(&mut s, &p, Msg::EndDrag).as_slice(),
            [Emission::Edit(bg_core::notebook::Edit::Trim(Some((
                1920, 3840
            ))))]
        ));
        // Dragging the end left past the start keeps one grid step.
        assert!(send(&mut s, &p, Msg::BeginDrag(Drag::To)).is_empty());
        assert!(send(&mut s, &p, Msg::DragTo(0)).is_empty());
        assert!(matches!(
            send(&mut s, &p, Msg::EndDrag).as_slice(),
            [Emission::Edit(bg_core::notebook::Edit::Trim(Some((
                0, 960
            ))))]
        ));
        assert!(matches!(
            send(&mut s, &p, Msg::ResetTrim).as_slice(),
            [Emission::Edit(bg_core::notebook::Edit::Trim(None))]
        ));
    }
}
