use std::error::Error;

use rhai::INT;
use thiserror::Error;

/// Why a campaign cannot be played to its end.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum RehearsalError {
    /// The game fails.
    #[error("the game fails in `{place}`")]
    Game {
        /// What was on the screen.
        place: String,
        /// The failure.
        #[source]
        source: Box<dyn Error + Send + Sync>,
    },
    /// Nothing happens any more.
    #[error("nothing goes on any more in `{place}`")]
    Stuck {
        /// What is on the screen.
        place: String,
    },
    /// The campaign goes on for ever.
    #[error("the campaign has no end, and is in `{place}`")]
    Endless {
        /// What is on the screen.
        place: String,
    },
    /// The map has no way to the place of a mission.
    #[error("no way goes to the place {place}")]
    NoWay {
        /// The place.
        place: INT,
    },
    /// The map has nothing to do any more.
    #[error("no mission waits for the player after {battles} battles")]
    NothingWaits {
        /// Battles of the campaign.
        battles: INT,
    },
}
