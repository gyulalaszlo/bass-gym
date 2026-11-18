//! Where everything in the beat grid goes. Pure: no painting and no input.
//!
//! The rects come from `beatgrid.layout.xml` (see `bg_layout`): this file fills in the
//! inputs it names, and derives the time axis and the note lane's lines from its slots.

use egui::{Rect, Vec2, vec2};

use super::{Metrics, Props};
use crate::view::WavePosition;
use crate::widgets::time_axis::TimeAxis;

/// Generated from `beatgrid.layout.xml`.
mod xml {
    include!(concat!(env!("OUT_DIR"), "/layouts/beatgrid.rs"));
}
use xml::BeatgridInputs;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The live score above the grid, if shown.
    pub staff: Option<Rect>,
    pub grid: Rect,
    /// Time to x, shared by the grid and the score.
    pub axis: TimeAxis,
    /// The visible time span.
    pub t0: f64,
    pub t1: f64,
    /// The chord band, if there are chords.
    pub chord_band: Option<Rect>,
    /// The waveform strip, above or below the grid, if shown.
    pub wave: Option<Rect>,
    /// The note lane: top, bottom and middle.
    pub lane_top: f32,
    pub lane_bottom: f32,
    pub mid: f32,
}

/// The size the grid wants at `width`.
pub fn size(props: &Props, m: &Metrics, width: f32) -> Vec2 {
    vec2(
        width,
        grid_height(props, m) + score_height(props) + wave_height(props, m),
    )
}

/// Where the waveform strip goes, if it's shown.
fn wave_position(props: &Props) -> Option<WavePosition> {
    props
        .wave
        .filter(|w| w.prefs.show)
        .map(|w| w.prefs.position)
}

/// The waveform strip and its gap from the grid.
fn wave_height(props: &Props, m: &Metrics) -> f32 {
    match (wave_position(props), props.wave) {
        (Some(_), Some(w)) => w.prefs.height + m.wave_gap,
        _ => 0.0,
    }
}

/// The grid: header, chord band (if any), note lane and footer.
fn grid_height(props: &Props, m: &Metrics) -> f32 {
    m.header + chord_band(props, m) + props.lane_height + m.footer
}

fn chord_band(props: &Props, m: &Metrics) -> f32 {
    if props.chords.is_empty() {
        0.0
    } else {
        m.chord_band
    }
}

fn score_height(props: &Props) -> f32 {
    props.score.map_or(0.0, |s| s.layout().height())
}

/// The length of the bar playing at `now` (or the first bar), in seconds.
fn bar_len(bars: &[bg_core::BarPlan], now: f64) -> f64 {
    bars.iter()
        .rev()
        .find(|b| b.start <= now)
        .or(bars.first())
        .map_or(2.0, |b| b.duration)
}

/// The visible time span `(t0, t1)`: `behind` and `ahead` bars of the bar at `now`,
/// divided by `zoom`. Exposed so owners can fetch only the data in view.
pub fn span(bars: &[bg_core::BarPlan], now: f64, behind: f64, ahead: f64, zoom: f64) -> (f64, f64) {
    let bar_len = bar_len(bars, now);
    (now - behind * bar_len / zoom, now + ahead * bar_len / zoom)
}

/// What `beatgrid.layout.xml` reads.
fn inputs(props: &Props, m: &Metrics) -> BeatgridInputs {
    let has_chords = !props.chords.is_empty();
    let band_height = m.chord_band - 4.0;
    BeatgridInputs {
        score_height: score_height(props),
        show_score: props.score.is_some(),
        header: m.header,
        has_chords,
        band_top: m.chord_band_top,
        band_height,
        // So the lane starts below the header and band, as without the band's inset.
        band_gap: m.header + m.chord_band - m.chord_band_top - band_height,
        footer: m.footer,
        wave_above: wave_position(props) == Some(WavePosition::AboveGrid),
        wave_below: wave_position(props) == Some(WavePosition::BelowGrid),
        wave_height: props.wave.map_or(0.0, |w| w.prefs.height),
        wave_gap: m.wave_gap,
    }
}

pub fn layout(props: &Props, m: &Metrics, rect: Rect) -> Layout {
    let slots = xml::layout(rect, &inputs(props, m));
    let (t0, t1) = span(
        props.bars,
        props.now,
        props.bars_behind,
        props.bars_ahead,
        props.zoom,
    );
    let (grid, lane) = (slots.grid, slots.lane);
    Layout {
        staff: slots.staff,
        grid,
        axis: TimeAxis::new(grid.x_range(), t0, t1),
        t0,
        t1,
        chord_band: slots.chord_band,
        wave: slots.wave_top.or(slots.wave_bottom),
        lane_top: lane.top(),
        lane_bottom: lane.bottom(),
        mid: lane.center().y,
    }
}

/// The played note under `pos`, if it's over the note lane or the waveform: the latest
/// one sounding at that time.
pub fn note_at(props: &Props, l: &Layout, pos: egui::Pos2) -> Option<usize> {
    let over_lane =
        (l.lane_top..=l.lane_bottom).contains(&pos.y) && l.grid.x_range().contains(pos.x);
    let over_wave = l.wave.is_some_and(|w| w.contains(pos));
    if !(over_lane || over_wave) {
        return None;
    }
    let t = l.axis.t(pos.x);
    // A little slack, so short notes can be hovered.
    let slack = 3.0 / l.axis.pps().max(1e-9);
    props.matcher.played.iter().rposition(|p| {
        let end = p.offset.unwrap_or(props.now).max(p.onset);
        p.onset - slack <= t && t <= end + slack && p.onset <= props.now
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Tokens;
    use crate::view::{WavePosition, WavePrefs};
    use crate::views::beatgrid::{LiveScore, LiveWave};
    use bg_core::{BarPlan, Matcher};
    use egui::pos2;

    fn props<'a>(bars: &'a [BarPlan], matcher: &'a Matcher) -> Props<'a> {
        Props {
            now: 10.0,
            bars,
            matcher,
            steps_per_beat: 2,
            bars_behind: 1.0,
            bars_ahead: 2.0,
            chords: &[],
            score: None,
            lane_height: 102.0,
            zoom: 1.0,
            wave: None,
        }
    }

    fn metrics() -> Metrics {
        Metrics::new(&Tokens::default())
    }

    fn rect() -> Rect {
        Rect::from_min_max(pos2(0.0, 0.0), pos2(300.0, 150.0))
    }

    #[test]
    fn the_grid_is_its_lane_plus_header_and_footer() {
        let matcher = Matcher::default();
        let p = props(&[], &matcher);
        // 30 header + 102 lane + 18 footer.
        assert_eq!(size(&p, &metrics(), 300.0).y, 150.0);
        let big = Metrics::new(&Tokens {
            text_scale: 1.5,
            ..Tokens::default()
        });
        assert_eq!(size(&p, &big, 300.0).y, 45.0 + 102.0 + 27.0);
    }

    #[test]
    fn now_line_sits_at_the_share_behind() {
        let matcher = Matcher::default();
        let p = props(&[], &matcher);
        let l = layout(&p, &metrics(), rect());
        // No bars: two seconds a bar, one behind and two ahead.
        assert_eq!((l.t0, l.t1), (8.0, 14.0));
        assert_eq!(l.axis.x(p.now), 100.0);
        assert_eq!(l.chord_band, None);
        assert_eq!(l.staff, None);
    }

    #[test]
    fn zoom_narrows_the_span_around_now() {
        let matcher = Matcher::default();
        let p = Props {
            zoom: 2.0,
            ..props(&[], &matcher)
        };
        let l = layout(&p, &metrics(), rect());
        assert_eq!((l.t0, l.t1), (9.0, 12.0));
        assert_eq!(l.axis.x(p.now), 100.0);
    }

    #[test]
    fn chords_push_the_lane_down() {
        let matcher = Matcher::default();
        let chords = vec![(0.0, 4.0, "C".to_owned())];
        let p = Props {
            chords: &chords,
            ..props(&[], &matcher)
        };
        let l = layout(&p, &metrics(), rect());
        let m = metrics();
        assert_eq!(l.lane_top, m.header + m.chord_band);
        assert!(l.chord_band.is_some());
    }

    #[test]
    fn larger_text_makes_room_for_itself() {
        let matcher = Matcher::default();
        let p = props(&[], &matcher);
        let big = Tokens {
            text_scale: 1.5,
            ..Tokens::default()
        };
        let normal = layout(&p, &metrics(), rect());
        let large = layout(&p, &Metrics::new(&big), rect());
        assert!(large.lane_top > normal.lane_top);
        assert!(large.lane_bottom < normal.lane_bottom);
    }

    #[test]
    fn the_score_goes_above_the_grid() {
        let matcher = Matcher::default();
        let live = LiveScore {
            chords: &[],
            scale: None,
            a4: 440.0,
            size: 8.0,
            targets: &[],
        };
        let p = Props {
            score: Some(live),
            ..props(&[], &matcher)
        };
        let h = live.layout().height();
        let full = Rect::from_min_size(pos2(0.0, 0.0), size(&p, &metrics(), 300.0));
        let l = layout(&p, &metrics(), full);
        assert_eq!(l.staff.map(|s| s.height()), Some(h));
        assert_eq!((l.grid.top(), l.grid.height()), (h, 150.0));
    }

    #[test]
    fn the_wave_goes_above_or_below_the_grid() {
        let matcher = Matcher::default();
        let mut prefs = WavePrefs {
            height: 40.0,
            ..WavePrefs::default()
        };
        let m = metrics();
        for position in [WavePosition::AboveGrid, WavePosition::BelowGrid] {
            prefs.position = position;
            let p = Props {
                wave: Some(LiveWave {
                    bins: &[],
                    prefs: &prefs,
                }),
                ..props(&[], &matcher)
            };
            let sz = size(&p, &m, 300.0);
            assert_eq!(sz.y, 150.0 + 40.0 + m.wave_gap);
            let l = layout(&p, &m, Rect::from_min_size(pos2(0.0, 0.0), sz));
            let wave = l.wave.unwrap();
            assert_eq!(wave.height(), 40.0);
            assert_eq!(l.grid.height(), 150.0);
            if position == WavePosition::AboveGrid {
                assert_eq!((wave.top(), l.grid.top()), (0.0, 40.0 + m.wave_gap));
            } else {
                assert_eq!((l.grid.top(), wave.bottom()), (0.0, sz.y));
            }
        }
        // Hidden: no strip, but the notes' meters can still use the scale.
        prefs.show = false;
        let p = Props {
            wave: Some(LiveWave {
                bins: &[],
                prefs: &prefs,
            }),
            ..props(&[], &matcher)
        };
        assert_eq!(size(&p, &m, 300.0).y, 150.0);
        assert_eq!(layout(&p, &m, rect()).wave, None);
    }

    #[test]
    fn span_follows_the_bar_at_now() {
        assert_eq!(span(&[], 10.0, 1.0, 2.0, 2.0), (9.0, 12.0));
    }

    #[test]
    fn hovering_finds_the_note_sounding_there() {
        let mut matcher = Matcher::default();
        matcher.on_onset(9.0, -10.0);
        matcher.on_offset(0, 9.2, -10.0, None);
        matcher.on_onset(9.5, -10.0);
        let p = props(&[], &matcher);
        let l = layout(&p, &metrics(), rect());
        let at = |t: f64, y: f32| note_at(&p, &l, pos2(l.axis.x(t), y));
        assert_eq!(at(9.1, l.mid), Some(0));
        assert_eq!(at(9.35, l.mid), None); // Between them, past the slack.
        assert_eq!(at(9.8, l.mid), Some(1)); // Still sounding.
        assert_eq!(at(9.1, 1.0), None); // Over the header.
    }
}
