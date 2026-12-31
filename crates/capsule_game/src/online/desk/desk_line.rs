use std::time::Instant;

use capsule_network::account::PlayerName;
use capsule_network::friend::{FriendState, FriendTie};
use capsule_network::link::PlayerLink;
use capsule_network::party::PartyState;

use super::{DeskNotice, DeskTrouble, FoundParty, PreparedEntry};
use crate::background::Pending;
use crate::online::room::{GatheredRoom, RoomStart};
use crate::settings::StoredAccount;

/// What ties the computer to the others.
#[derive(Debug, Default)]
pub(super) enum DeskLine {
    /// Nothing does.
    #[default]
    Closed,
    /// Nothing does until another try.
    Resting {
        /// When it comes.
        until: Instant,
    },
    /// The computer makes what it needs to be known.
    Preparing(Pending<Result<PreparedEntry, DeskTrouble>>),
    /// The player is online, or about to be.
    Open(Box<OpenLine>),
}

/// The tie between a computer and the others.
#[derive(Debug)]
pub(super) struct OpenLine {
    pub(super) link: PlayerLink,
    pub(super) account: StoredAccount,
    /// What the player knows of the others, once they are online.
    pub(super) lobby: Option<Lobby>,
    /// The game that the party is about to play.
    pub(super) room: Option<GatheredRoom>,
    /// That game once everybody is there, as long as something that somebody has won is on its way.
    pub(super) start: Option<Box<RoomStart>>,
    /// Whether the party plays.
    pub(super) is_playing: bool,
}

/// What a player who is online knows of the others.
#[derive(Debug, Default)]
pub(super) struct Lobby {
    pub(super) friends: Vec<FriendState>,
    pub(super) party: PartyState,
    /// The parties that everybody may come into, once the server has told them.
    pub(super) parties: Option<Vec<FoundParty>>,
}

impl Lobby {
    /// Learns who the friends are now, and gives what the player has to be told of them.
    pub(super) fn meet(&mut self, friends: Vec<FriendState>) -> Vec<DeskNotice> {
        let former = std::mem::replace(&mut self.friends, friends);
        let before = |now: &FriendState| former.iter().find(|friend| friend.name == now.name);
        let mut notices = Vec::new();
        for friend in &self.friends {
            let before = before(friend);
            if friend.has_invited && !before.is_some_and(|before| before.has_invited) {
                notices.push(DeskNotice::Invited(friend.name.clone()));
            }
            if friend.tie == FriendTie::Asks && before.is_none_or(|before| before.tie != FriendTie::Asks) {
                notices.push(DeskNotice::Asked(friend.name.clone()));
            }
        }
        notices
    }

    /// Learns who is in the party now, and gives what the player has to be told of them.
    pub(super) fn gather(&mut self, party: PartyState) -> Vec<DeskNotice> {
        let former = std::mem::replace(&mut self.party, party);
        // Those who are there before the player have not come.
        let is_arriving = former.members.len() <= 1 && self.party.own > 0;
        let is_new = |name: &PlayerName| !former.members.iter().any(|member| member.name == *name);
        let members = self.party.members.iter().enumerate();
        let others = members.filter(|(rank, _)| *rank != self.party.own && !is_arriving);
        others
            .filter(|(_, member)| is_new(&member.name))
            .map(|(_, member)| DeskNotice::Joined(member.name.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use capsule_network::account::PublicKey;
    use capsule_network::party::{MemberNote, MemberState, PartyMember};

    use super::*;

    fn name(text: &str) -> PlayerName {
        text.parse().expect("a valid name")
    }

    fn friend(text: &str, tie: FriendTie, has_invited: bool) -> FriendState {
        FriendState {
            name: name(text),
            tie,
            has_invited,
            presence: None,
        }
    }

    #[test]
    fn a_player_is_told_once_of_what_is_asked() {
        let mut lobby = Lobby::default();
        let asks = friend("Mana", FriendTie::Asks, false);
        let told = lobby.meet(vec![asks.clone(), friend("Sho", FriendTie::Friend, false)]);
        assert_eq!(told, [DeskNotice::Asked(name("Mana"))]);
        let told = lobby.meet(vec![asks.clone(), friend("Sho", FriendTie::Friend, true)]);
        assert_eq!(told, [DeskNotice::Invited(name("Sho"))]);
        let told = lobby.meet(vec![asks, friend("Sho", FriendTie::Friend, true)]);
        assert!(told.is_empty());
    }

    #[test]
    fn a_player_is_told_of_those_who_come_but_not_of_those_they_join() {
        let party = |names: &[&str], own| PartyState {
            members: names
                .iter()
                .map(|text| PartyMember {
                    key: PublicKey::new([0; PublicKey::BYTES]),
                    name: name(text),
                    state: MemberState::Away,
                    note: MemberNote::default(),
                    trip: None,
                })
                .collect(),
            own,
            ..PartyState::default()
        };
        let mut lobby = Lobby::default();
        assert!(lobby.gather(party(&["Kou"], 0)).is_empty());
        assert_eq!(
            lobby.gather(party(&["Kou", "Mana"], 0)),
            [DeskNotice::Joined(name("Mana"))]
        );
        assert!(lobby.gather(party(&["Kou"], 0)).is_empty());
        assert!(lobby.gather(party(&["Sho", "Mana", "Kou"], 2)).is_empty());
        assert_eq!(
            lobby.gather(party(&["Sho", "Mana", "Kou", "Usagi"], 2)),
            [DeskNotice::Joined(name("Usagi"))]
        );
    }
}
