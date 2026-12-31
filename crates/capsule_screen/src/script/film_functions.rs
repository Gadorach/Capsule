use capsule_content::definition::common::DefinitionId;
use capsule_script::engine::DescribedFunctions as _;
use rhai::Engine;

use super::ScreenState;
use super::failure::{Outcome, failure};
use super::screen_state::UnknownFile;
use crate::board::Shared;

/// Lets the scripts show the films.
pub(super) fn register(engine: &mut Engine) {
    engine
        .describe_fn(
            "film",
            ["screen", "film"],
            "Shows a film from its beginning, under everything else.",
            |screen: &mut Shared<ScreenState>, name: &str| start(screen, name),
        )
        .describe_get(
            "is_film_over",
            "Whether the film has nothing to show any more.",
            |screen: &mut Shared<ScreenState>| screen.lock().is_film_over,
        );
}

/// Shows a film from its beginning, under everything else the screen has.
fn start(screen: &Shared<ScreenState>, name: &str) -> Outcome<()> {
    let film: DefinitionId = name.parse().map_err(failure)?;
    let mut state = screen.lock();
    if !state.shelf.library().films.contains_key(&film) {
        return Err(failure(UnknownFile::Film { name: film }));
    }
    state.film = Some(film);
    state.is_film_over = false;
    Ok(())
}
