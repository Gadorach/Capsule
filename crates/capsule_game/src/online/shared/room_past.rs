use capsule_network::message::{SharedData, SharedDataError};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::RoomContent;
use crate::activity::SessionPast;
use crate::audio::SoundsPast;

/// Where a game that several computers play can be taken up by whoever comes late.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomPast {
    /// What everybody plays with.
    pub content: RoomContent,
    /// The game right before its last screen.
    pub session: SessionPast,
    /// Who speaks by then.
    pub sounds: SoundsPast,
}

/// Nobody can take a game up from somewhere.
#[derive(Debug, Error)]
pub enum RoomPastError {
    /// It cannot be packed or unpacked.
    #[error("cannot share where the game is")]
    Data(#[from] SharedDataError),
    /// It cannot be written or read.
    #[error("cannot understand where the game is")]
    Text(#[from] serde_json::Error),
    /// Another computer would not have the same game.
    #[error("the screen `{screen}` is given something that another computer cannot have")]
    Unshared {
        /// The screen.
        screen: String,
    },
}

impl RoomPast {
    /// Packs it for those who come late.
    ///
    /// # Errors
    /// Fails when it takes too much room, or when it would not be the same on another computer.
    pub fn pack(&self) -> Result<SharedData, RoomPastError> {
        let data = SharedData::pack(&serde_json::to_vec(self)?)?;
        if Self::unpack(&data)?.session.digest() != self.session.digest() {
            return Err(RoomPastError::Unshared {
                screen: self.session.screen.to_string(),
            });
        }
        Ok(data)
    }

    /// Unpacks what the computer that keeps the party has told.
    ///
    /// # Errors
    /// Fails when it has no meaning.
    pub fn unpack(data: &SharedData) -> Result<Self, RoomPastError> {
        Ok(serde_json::from_slice(&data.unpack()?)?)
    }
}
