use crate::account::{PlayerName, PublicKey};
use crate::party::{MemberNote, MemberState};
use crate::room::{GameNumber, RoomPlace};

/// A player of a party that this computer keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guest {
    /// What the computers know the player by.
    pub id: PublicKey,
    /// The name.
    pub name: PlayerName,
    /// Whether the player waits for the others to play.
    pub is_ready: bool,
    /// What the player shows the others.
    pub note: MemberNote,
    /// Milliseconds that a message takes to go to the player and back, as the others have been told it last.
    pub trip: Option<u16>,
    /// The game that is shared with the others and the place there.
    pub seat: Option<(GameNumber, RoomPlace)>,
}

impl Guest {
    /// What the others of the party see.
    pub const fn state(&self) -> MemberState {
        match self.seat {
            Some(_) => MemberState::Playing,
            None if self.is_ready => MemberState::Ready,
            None => MemberState::Away,
        }
    }
}
