use serde::{Deserialize, Serialize};

use super::{MemberState, PartyMember, PartyPass};
use crate::room::RoomPlace;

/// The party of a player, who is alone in it as long as nobody comes.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PartyState {
    /// Everybody, the first one being who chooses what is played.
    pub members: Vec<PartyMember>,
    /// Rank of the player.
    pub own: usize,
    /// Whether a game goes on that those who do not play it can come into.
    pub is_open: bool,
    /// What lets others in, or nothing when nobody else can come.
    pub pass: Option<PartyPass>,
    /// What lets everybody in, as long as everybody may come into a party that the server keeps.
    pub public_pass: Option<PartyPass>,
}

impl PartyState {
    /// Whether a game has a place for everybody and for nobody else.
    #[must_use]
    pub const fn is_full(&self) -> bool {
        self.members.len() >= RoomPlace::COUNT
    }

    /// Whether everybody may come, and not only the friends of those who are there.
    #[must_use]
    pub const fn is_public(&self) -> bool {
        self.public_pass.is_some()
    }

    /// Whether there is somebody to play with and everybody waits for it.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.members.len() > 1
            && self
                .members
                .iter()
                .all(|member| member.state == MemberState::Ready)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::PublicKey;
    use crate::party::MemberNote;

    #[test]
    fn a_party_plays_once_everybody_waits_for_it() {
        let party = |states: &[MemberState]| PartyState {
            members: states
                .iter()
                .map(|state| PartyMember {
                    key: PublicKey::new([0; PublicKey::BYTES]),
                    name: "Kou".parse().expect("a name"),
                    state: *state,
                    note: MemberNote::default(),
                    trip: None,
                })
                .collect(),
            ..PartyState::default()
        };
        use MemberState::{Away, Playing, Ready};
        assert!(party(&[Ready, Ready]).is_ready());
        for states in [&[Ready] as &[_], &[Ready, Away], &[Playing, Ready], &[]] {
            assert!(!party(states).is_ready(), "{states:?}");
        }
    }
}
