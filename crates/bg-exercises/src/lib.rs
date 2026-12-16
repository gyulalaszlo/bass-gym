//! Exercise types. To add one: implement [`bg_ui::ExerciseType`] in a new module and
//! list it in [`all`].

pub mod accompaniment;
pub mod basic_chords;
pub mod basic_scales;
pub mod basic_timing;
mod fake_session;
pub mod live_wave;
pub mod timing_session;

use bg_ui::ExerciseType;

/// The registry shown in the sidebar, in display order.
pub fn all() -> Vec<Box<dyn ExerciseType>> {
    vec![
        Box::new(basic_timing::BasicTiming::default()),
        Box::new(basic_timing::BasicTiming::scales()),
        Box::new(basic_chords::BasicChords::default()),
        Box::new(basic_chords::BasicChords::notebook()),
    ]
}
