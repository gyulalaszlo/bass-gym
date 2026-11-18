//! Paints input levels as a DJ-style waveform along a [`TimeAxis`], coloured by how the
//! energy splits between the low, mid and high bands. The scale is a fixed dB window
//! ([`DbScale`]), so the same loudness has the same height everywhere: nothing zooms to
//! fit what's in view.
//!
//! Two layers: the sample peak, faint, and the RMS body, solid. A note's attack loudness
//! (an RMS) lines up with the body.

use bg_audio::TimedBin;
use bg_dsp::levels::BIN_MS;
use egui::{Color32, Mesh, Painter, Rect, Shape, Stroke, pos2};

use crate::view::{DbScale, WaveShape};
use crate::widgets::time_axis::TimeAxis;

/// Guide lines every this many dB below the top.
const GUIDE_STEP_DB: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpectralStyle {
    pub scale: DbScale,
    pub shape: WaveShape,
    /// Colours of the low, mid and high bands.
    pub bands: [Color32; 3],
    /// How much each band counts towards the colour (`WavePrefs.band_weights`).
    pub weights: [f32; 3],
    /// How strongly the sample peaks show behind the body.
    pub peak_alpha: f32,
    pub guide: Color32,
}

/// What falls in one screen column.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Column {
    pub peak: f32,
    /// RMS of all bands together.
    pub rms: f32,
    /// Mean energy per band.
    pub energy: [f32; 3],
}

/// Folds `bins` into `width` columns of 1 pt from `left`. A bin covers every column it
/// overlaps, so a wide bin spans several columns and narrow ones share one.
pub fn columns(bins: &[TimedBin], axis: TimeAxis, left: f32, width: usize) -> Vec<Option<Column>> {
    let mut cols: Vec<Option<(Column, u32)>> = vec![None; width];
    let len = BIN_MS as f64 / 1000.0;
    for b in bins {
        let x0 = axis.x(b.time) - left;
        let x1 = axis.x(b.time + len) - left;
        if x1 < 0.0 || x0 >= width as f32 {
            continue;
        }
        let first = x0.max(0.0).floor() as usize;
        let last = (x1.ceil() as usize).clamp(first + 1, width);
        let energy = [b.bin.low, b.bin.mid, b.bin.high].map(|v| v * v);
        for c in &mut cols[first..last] {
            let (col, n) = c.get_or_insert_default();
            col.peak = col.peak.max(b.bin.peak);
            for (e, v) in col.energy.iter_mut().zip(energy) {
                *e += v;
            }
            *n += 1;
        }
    }
    cols.into_iter()
        .map(|c| {
            c.map(|(mut col, n)| {
                col.energy = col.energy.map(|e| e / n as f32);
                col.rms = col.energy.iter().sum::<f32>().sqrt();
                col
            })
        })
        .collect()
}

/// The colour of a column with this band energy: the band colours mixed by their
/// share of the amplitude, each times its weight.
pub fn band_colour(energy: [f32; 3], bands: [Color32; 3], weights: [f32; 3]) -> Color32 {
    let w: Vec<f32> = energy
        .iter()
        .zip(weights)
        .map(|(e, k)| e.max(0.0).sqrt() * k.max(0.0))
        .collect();
    let sum: f32 = w.iter().sum();
    if sum <= 0.0 {
        return bands[0];
    }
    let mix = |f: fn(&Color32) -> u8| {
        let v: f32 = bands
            .iter()
            .zip(&w)
            .map(|(c, w)| f(c) as f32 * w / sum)
            .sum();
        v.round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(mix(Color32::r), mix(Color32::g), mix(Color32::b))
}

/// The y range drawn for a height (0..1) in `rect`.
pub fn span_y(rect: Rect, shape: WaveShape, h: f32) -> (f32, f32) {
    match shape {
        WaveShape::Mirrored => {
            let (mid, half) = (rect.center().y, rect.height() / 2.0 - 1.0);
            (mid - h * half, mid + h * half)
        }
        WaveShape::FromBaseline => {
            let bottom = rect.bottom() - 1.0;
            (bottom - h * (rect.height() - 2.0), bottom)
        }
    }
}

/// Where a level's mark goes: one y from the baseline, two (above and below) mirrored.
pub fn level_ys(rect: Rect, shape: WaveShape, h: f32) -> Vec<f32> {
    let (top, bottom) = span_y(rect, shape, h);
    match shape {
        WaveShape::Mirrored => vec![top, bottom],
        WaveShape::FromBaseline => vec![top],
    }
}

/// Paints `bins` in `rect`.
pub fn paint(p: &Painter, rect: Rect, axis: TimeAxis, bins: &[TimedBin], style: &SpectralStyle) {
    let mut db = style.scale.top_db - GUIDE_STEP_DB;
    while db > style.scale.top_db - style.scale.range_db {
        for y in level_ys(rect, style.shape, style.scale.height(db)) {
            p.hline(rect.x_range(), y, Stroke::new(1.0, style.guide));
        }
        db -= GUIDE_STEP_DB;
    }
    let width = rect.width().ceil().max(0.0) as usize;
    let mut mesh = Mesh::default();
    for (i, col) in columns(bins, axis, rect.left(), width)
        .into_iter()
        .enumerate()
    {
        let Some(col) = col else { continue };
        let x = rect.left() + i as f32;
        let colour = band_colour(col.energy, style.bands, style.weights);
        let mut bar = |h: f32, c: Color32| {
            let (top, bottom) = span_y(rect, style.shape, h);
            let (top, bottom) = match style.shape {
                WaveShape::Mirrored => (
                    top.min(rect.center().y - 0.5),
                    bottom.max(rect.center().y + 0.5),
                ),
                WaveShape::FromBaseline => (top.min(bottom - 0.5), bottom),
            };
            mesh.add_colored_rect(Rect::from_min_max(pos2(x, top), pos2(x + 1.0, bottom)), c);
        };
        bar(
            style.scale.amp_height(col.peak),
            colour.gamma_multiply(style.peak_alpha),
        );
        bar(style.scale.amp_height(col.rms), colour);
    }
    p.add(Shape::mesh(mesh));
}

/// How [`paint_ticks`] marks notes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TickStyle {
    pub width: f32,
    /// Least length; otherwise a mark spans the attack ([`bg_dsp::levels::ATTACK_MS`]).
    pub min_len: f32,
}

/// Marks each note's attack loudness on a waveform painted in `rect` with `style`:
/// `notes` are (onset, level in dBFS, colour).
pub fn paint_ticks(
    p: &Painter,
    rect: Rect,
    axis: TimeAxis,
    style: &SpectralStyle,
    ticks: TickStyle,
    notes: impl Iterator<Item = (f64, f32, Color32)>,
) {
    let attack = bg_dsp::levels::ATTACK_MS as f64 / 1000.0;
    for (onset, level, colour) in notes {
        let xs = axis.x(onset);
        let xe = axis.x(onset + attack).max(xs + ticks.min_len);
        for y in level_ys(rect, style.shape, style.scale.height(level)) {
            p.hline(xs..=xe, y, Stroke::new(ticks.width, colour));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bg_dsp::LevelBin;
    use egui::Rangef;

    fn bin(time: f64, peak: f32) -> TimedBin {
        TimedBin {
            time,
            bin: LevelBin {
                start: 0,
                peak,
                low: peak * 0.5,
                mid: 0.0,
                high: 0.0,
            },
        }
    }

    #[test]
    fn wide_bins_cover_every_column_they_reach() {
        // 1000 pt a second: a 5 ms bin is 5 columns.
        let axis = TimeAxis::new(Rangef::new(0.0, 100.0), 0.0, 0.1);
        let cols = columns(&[bin(0.010, 0.5)], axis, 0.0, 100);
        let filled: Vec<usize> = (0..100).filter(|&i| cols[i].is_some()).collect();
        assert_eq!(filled, [10, 11, 12, 13, 14]);
        assert_eq!(cols[12].unwrap().peak, 0.5);
        assert!((cols[12].unwrap().rms - 0.25).abs() < 1e-6);
    }

    #[test]
    fn narrow_bins_share_a_column_keeping_the_highest_peak() {
        // 100 pt a second: 10 ms a column, two bins each.
        let axis = TimeAxis::new(Rangef::new(0.0, 100.0), 0.0, 1.0);
        let cols = columns(
            &[bin(0.0, 0.2), bin(0.005, 0.6), bin(2.0, 1.0)],
            axis,
            0.0,
            100,
        );
        let c = cols[0].unwrap();
        assert_eq!(c.peak, 0.6);
        // Mean energy of 0.1² and 0.3².
        assert!((c.rms - 0.05f32.sqrt()).abs() < 1e-6);
        assert!(cols[2..].iter().all(Option::is_none));
    }

    #[test]
    fn colours_mix_by_weighted_band_share() {
        let bands = [
            Color32::from_rgb(0, 0, 200),
            Color32::from_rgb(200, 0, 0),
            Color32::WHITE,
        ];
        let weights = [1.0, 2.0, 4.0];
        assert_eq!(band_colour([1.0, 0.0, 0.0], bands, weights), bands[0]);
        assert_eq!(band_colour([0.0, 0.0, 0.0], bands, weights), bands[0]);
        // Mid at a quarter of low's amplitude, weighted 2: a third of the colour.
        let c = band_colour([1.0, 0.25 * 0.25, 0.0], bands, weights);
        assert_eq!((c.r(), c.b()), (67, 133));
        // Weighted the same, mid's quarter amplitude is a fifth of the colour.
        let c = band_colour([1.0, 0.25 * 0.25, 0.0], bands, [1.0, 1.0, 1.0]);
        assert_eq!((c.r(), c.b()), (40, 160));
        // A band weighted 0 doesn't show at all.
        let c = band_colour([1.0, 1.0, 1.0], bands, [1.0, 0.0, 0.0]);
        assert_eq!(c, bands[0]);
    }

    #[test]
    fn shapes_place_levels() {
        let r = Rect::from_min_max(pos2(0.0, 0.0), pos2(10.0, 42.0));
        assert_eq!(span_y(r, WaveShape::Mirrored, 1.0), (1.0, 41.0));
        assert_eq!(span_y(r, WaveShape::FromBaseline, 0.5), (21.0, 41.0));
        assert_eq!(level_ys(r, WaveShape::Mirrored, 0.5).len(), 2);
    }
}
