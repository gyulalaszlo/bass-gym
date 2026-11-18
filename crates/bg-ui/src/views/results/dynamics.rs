//! Dynamics over time: every played note's loudness relative to the session's median,
//! so uneven playing shows as spread around the zero line.

use bg_core::scoring::NoteLevel;
use egui::{Align2, Pos2, Rect, Sense, Stroke, pos2, vec2};

use super::format_duration;
use super::theme::Theme;

/// The plot's range either side of the median, in dB. Louder or softer notes sit at
/// the edge.
pub const RANGE_DB: f32 = 12.0;

/// Where a relative level goes, from 1 (top, `RANGE_DB` louder) to 0 (bottom).
pub fn level_share(rel_db: f32) -> f32 {
    (0.5 + rel_db / (2.0 * RANGE_DB)).clamp(0.0, 1.0)
}

/// The note nearest `pos` among `points`, if one is within `radius`.
pub fn nearest(points: &[Pos2], pos: Pos2, radius: f32) -> Option<usize> {
    points
        .iter()
        .enumerate()
        .map(|(i, p)| (i, p.distance(pos)))
        .filter(|&(_, d)| d <= radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Each note as a dot at its loudness (± dB from the median) over the session, in its
/// grade colour; accented notes as rings. Hovering a note shows its numbers.
pub fn dynamics_timeline(
    ui: &mut egui::Ui,
    theme: &Theme,
    notes: &[NoteLevel],
    duration: f64,
    reference_db: f32,
) {
    let (tt, dt) = (&theme.timeline, &theme.dynamics);
    let size = vec2(ui.available_width(), dt.height);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter_at(rect);
    let t = p.text(
        rect.left_top(),
        Align2::LEFT_TOP,
        "DYNAMICS OVER TIME",
        tt.title_font.clone(),
        tt.title,
    );
    p.hline(t.x_range(), t.bottom() + 1.0, Stroke::new(1.0, tt.title));
    p.text(
        pos2(t.right() + 12.0, t.center().y),
        Align2::LEFT_CENTER,
        format!("MEDIAN {reference_db:.1} dBFS"),
        tt.axis_font.clone(),
        tt.label,
    );
    let axis_font = tt.axis_font.clone();
    let plot = Rect::from_min_max(
        Pos2::new(rect.left() + tt.left, t.bottom() + tt.top),
        Pos2::new(
            rect.right() - tt.right,
            rect.bottom() - axis_font.size - 6.0,
        ),
    );
    let duration = duration.max(notes.last().map_or(0.0, |n| n.time)).max(1e-6);
    let x_of = |t: f64| plot.left() + (t / duration) as f32 * plot.width();
    let y_of = |db: f32| plot.bottom() - level_share(db) * plot.height();

    // The ±3 dB band counts as even playing.
    p.rect_filled(
        Rect::from_x_y_ranges(plot.x_range(), y_of(dt.even_db)..=y_of(-dt.even_db)),
        0.0,
        dt.even_band,
    );
    for db in [RANGE_DB, RANGE_DB / 2.0, 0.0, -RANGE_DB / 2.0, -RANGE_DB] {
        let stroke = if db == 0.0 {
            dt.median
        } else {
            Stroke::new(1.0, tt.guides[0].gamma_multiply(tt.guide_alpha))
        };
        p.hline(plot.x_range(), y_of(db), stroke);
        p.text(
            Pos2::new(plot.left() - 4.0, y_of(db)),
            Align2::RIGHT_CENTER,
            match db {
                0.0 => "0".to_owned(),
                db => format!("{db:+.0}"),
            },
            axis_font.clone(),
            tt.label,
        );
    }
    p.text(
        Pos2::new(plot.right() + 4.0, y_of(0.0)),
        Align2::LEFT_CENTER,
        "dB",
        axis_font.clone(),
        tt.label,
    );
    p.text(
        Pos2::new(plot.left(), plot.bottom() + 4.0),
        Align2::LEFT_TOP,
        "0:00",
        axis_font.clone(),
        tt.label,
    );
    p.text(
        Pos2::new(plot.right(), plot.bottom() + 4.0),
        Align2::RIGHT_TOP,
        format_duration(duration),
        axis_font,
        tt.label,
    );

    let points: Vec<Pos2> = notes
        .iter()
        .map(|n| pos2(x_of(n.time), y_of(n.rel_db)))
        .collect();
    for (n, &at) in notes.iter().zip(&points) {
        let colour = n.grade.map_or(dt.extra, |g| theme.grades.get(g));
        if n.accent {
            p.circle_stroke(at, dt.accent_radius, Stroke::new(1.5, colour));
        } else {
            p.circle_filled(at, dt.dot_radius, colour);
        }
    }
    let hovered = resp
        .hover_pos()
        .and_then(|pos| nearest(&points, pos, dt.hover_radius));
    if let Some(i) = hovered {
        let n = notes[i];
        p.circle_stroke(
            points[i],
            dt.accent_radius + 2.0,
            Stroke::new(1.0, tt.title),
        );
        resp.on_hover_ui_at_pointer(|ui| {
            let kind = match (n.grade, n.accent) {
                (None, _) => "Extra note",
                (_, true) => "Accented note",
                _ => "Note",
            };
            ui.label(
                egui::RichText::new(format!(
                    "{kind} at {}\n{:+.1} dB from the median ({:.1} dBFS)",
                    format_duration(n.time),
                    n.rel_db,
                    reference_db + n.rel_db,
                ))
                .font(tt.tooltip_font.clone()),
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_map_around_the_middle_and_clamp() {
        assert_eq!(level_share(0.0), 0.5);
        assert_eq!(level_share(RANGE_DB), 1.0);
        assert_eq!(level_share(-RANGE_DB / 2.0), 0.25);
        assert_eq!(level_share(-40.0), 0.0);
    }

    #[test]
    fn the_nearest_point_in_reach_is_hovered() {
        let pts = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(30.0, 0.0)];
        assert_eq!(nearest(&pts, pos2(7.0, 1.0), 6.0), Some(1));
        assert_eq!(nearest(&pts, pos2(20.0, 0.0), 6.0), None);
    }
}
