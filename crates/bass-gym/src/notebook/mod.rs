//! The notebook screen: entries in folders, their metadata and score editor, playback,
//! and practice. A tier-3 kit program owned by the app shell.

mod effects;
pub mod model;
mod msg;
mod sync;
pub mod theme;
mod update;
mod view;

use bg_audio::AudioEngine;
use bg_ui::kit::{self, Emit};

use effects::Effect;

pub use model::Model;
pub use msg::Msg;

pub struct Screen;

impl kit::Program for Screen {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Ctx = AudioEngine;

    fn update(model: &mut Model, msg: Msg, fx: &mut Emit<Effect>) {
        update::update(model, msg, fx);
    }

    fn run(effect: Effect, engine: &mut AudioEngine, out: &mut Emit<Msg>) {
        effects::run(effect, engine, out);
    }
}

/// Updates the notebook with `msgs` and runs its effects.
pub fn dispatch(
    model: &mut Model,
    engine: &mut AudioEngine,
    msgs: impl IntoIterator<Item = Msg>,
) -> bool {
    kit::dispatch::<Screen>(model, engine, msgs)
}

pub use sync::sync;
pub use view::view;
