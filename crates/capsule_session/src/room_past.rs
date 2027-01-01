use capsule_network::message::{SharedData, SharedDataError};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use thiserror::Error;

use super::{RoomContent, SessionPast, SoundsPast};

/// Where a game that several computers play can be taken up by whoever comes late.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomPast<Owner> {
    /// What everybody plays with.
    pub content: RoomContent<Owner>,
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

impl<Owner: DeserializeOwned> RoomPast<Owner> {
    /// Packs it for those who come late.
    ///
    /// # Errors
    /// Fails when it takes too much room, or when it would not be the same on another computer.
    pub fn pack(&self) -> Result<SharedData, RoomPastError>
    where
        Owner: Serialize,
    {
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

#[cfg(test)]
mod tests {
    use super::*;
    use capsule_screen::player::{ScreenClock, ScreenOpening};
    use rhai::Dynamic;

    #[test]
    fn a_shared_opening_keeps_the_previous_ports_and_saves() {
        let mut opening = ScreenOpening::new("online_battle".parse().unwrap(), 42);
        opening.names.give(1, "Guest".into());
        opening.clock = ScreenClock::from(731);
        opening.saved.guest.set("choice".into(), Dynamic::from_int(17));
        opening.arguments.insert("round".into(), Dynamic::from_int(3));
        let session = SessionPast::before(&opening, None, None);
        let digest = session.digest();
        opening.saved.guest.set("choice".into(), Dynamic::from_int(4));
        opening.names.give(1, "New".into());
        let past = RoomPast::<String> {
            content: RoomContent {
                edition: "host".into(),
                voices: Default::default(),
                gifts: Vec::new(),
                prizes: Vec::new(),
            },
            session,
            sounds: SoundsPast {
                chance: 51,
                ..Default::default()
            },
        };
        let read = RoomPast::<String>::unpack(&past.pack().unwrap()).unwrap();
        assert_eq!(read.sounds, past.sounds);
        assert_eq!(read.session.digest(), digest);
        let restored = read.session.opening();
        assert_eq!(restored.seed, 42);
        assert_eq!(restored.clock.ticks(), 731);
        assert_eq!(restored.names.name(1), "Guest");
        assert_eq!(restored.saved.guest.get("choice").unwrap().as_int(), Ok(17));
        assert_eq!(restored.arguments["round"].as_int(), Ok(3));
        assert!(RoomPast::<String>::unpack(&SharedData::default()).is_err());
    }
}
