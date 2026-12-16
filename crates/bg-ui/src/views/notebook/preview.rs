//! A notebook entry's first bars, as a small score with a colour stripe. A tier-1 view.

use std::convert::Infallible;

use bg_core::TimeSignature;
use bg_core::harmony::Scale;
use bg_core::score::{KeySignature, ScoreBar};
use egui::{Color32, Painter, Rangef, Rect, Sense, Ui, vec2};

use crate::kit::{Emit, View};
use crate::theme::Tokens;
use crate::widgets::score::{self, Lead, ScoreView, StaffLayout, lead_width};
use crate::widgets::time_axis::TimeAxis;

pub struct Preview;

pub struct Props<'a> {
    pub bars: &'a [ScoreBar],
    pub key: Scale,
    pub sig: TimeSignature,
    pub colour: Option<Color32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub background: Color32,
    pub stripe: f32,
    pub rounding: f32,
    pub min_height: f32,
    pub spacing: f32,
    pub score: score::Theme,
}

impl Theme {
    pub fn new(t: &Tokens) -> Self {
        Self {
            background: t.bg(),
            stripe: t.em(4.0),
            rounding: 2.0,
            min_height: t.em(30.0),
            spacing: t.em(5.0).max(3.0),
            score: score::Theme::from(t),
        }
    }
}

impl From<&Tokens> for Theme {
    fn from(t: &Tokens) -> Self {
        Self::new(t)
    }
}

/// The staff layout of `bars` at this theme's spacing.
pub fn layout(bars: &[ScoreBar], theme: &Theme) -> StaffLayout {
    let (lo, hi) = bg_core::score::extent(bars);
    StaffLayout {
        spacing: theme.spacing,
        lo,
        hi,
        labels: false,
    }
}

/// The height a preview of `bars` takes.
pub fn height(bars: &[ScoreBar], theme: &Theme) -> f32 {
    layout(bars, theme).height().max(theme.min_height)
}

impl View for Preview {
    type Props<'a> = Props<'a>;
    type Theme = Theme;
    type Emission = Infallible;

    fn view(p: &Props, theme: &Theme, ui: &mut Ui, _out: &mut Emit<Infallible>) {
        let h = height(p.bars, theme);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        paint(ui.painter(), rect, p, theme);
    }
}

/// Paints a preview into `rect`, for the list and the view.
pub fn paint(painter: &Painter, rect: Rect, p: &Props, theme: &Theme) {
    painter.rect_filled(rect, theme.rounding, theme.background);
    let Some(first) = p.bars.first() else {
        return;
    };
    let last = p.bars.last().unwrap_or(first);
    if let Some(colour) = p.colour {
        let stripe = Rect::from_min_size(rect.min, vec2(theme.stripe, rect.height()));
        painter.rect_filled(stripe, theme.rounding, colour);
    }
    let layout = layout(p.bars, theme);
    let key = KeySignature::of(&p.key);
    let lead = lead_width(layout.spacing, true, Some(key));
    let axis = TimeAxis::new(
        Rangef::new(rect.left() + lead, rect.right()),
        first.start,
        last.end,
    );
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(rect));
    ScoreView {
        bars: p.bars,
        axis,
        layout,
        lead: Some(Lead {
            clef: true,
            key: Some(key),
            sig: Some(p.sig),
        }),
        ghosts: &[],
    }
    .paint(&painter, rect, &theme.score);
}
