use capsule_network::lockstep::StatesDiffer;

use crate::activity::ActivityError;

/// Why a game that several computers play is over before everybody has left it.
#[derive(Debug)]
pub enum RoomEnd {
    /// The computers do not have the same game any more.
    StatesDiffer(StatesDiffer),
    /// The others have all left it before the player could come into it.
    TooLate,
    /// The other player of a battle that counts for the server has left it.
    Deserted,
    /// This computer cannot do what it has to.
    Failed(anyhow::Error),
}

impl From<ActivityError> for RoomEnd {
    fn from(error: ActivityError) -> Self {
        Self::Failed(error.into())
    }
}

impl From<anyhow::Error> for RoomEnd {
    fn from(error: anyhow::Error) -> Self {
        Self::Failed(error)
    }
}

impl From<StatesDiffer> for RoomEnd {
    fn from(difference: StatesDiffer) -> Self {
        Self::StatesDiffer(difference)
    }
}
