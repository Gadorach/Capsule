use capsule_network::party::{PartyPass, PartyState};
use capsule_network::room::RoomPlace;

/// Those who play together, whom Discord counts after the second line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CardParty {
    /// What sets it apart from the other ones, which everybody can read.
    pub(crate) name: String,
    /// How many there are.
    pub(crate) players: usize,
    /// How many there can be.
    pub(crate) most: usize,
    /// What Discord gives to those who ask to come, if others can.
    pub(crate) pass: Option<PartyPass>,
}

impl CardParty {
    /// The players of a battle on this computer, when there are several of the `most` who can share its screen.
    pub(super) fn here(name: &str, players: usize, most: usize) -> Option<Self> {
        (players > 1).then(|| Self {
            name: name.to_owned(),
            players,
            most,
            pass: None,
        })
    }

    /// The party of a player who is online, when somebody is with them or when they wait for others where they are.
    pub(super) fn online(party: &PartyState, waits: bool) -> Option<Self> {
        let players = party.members.len();
        let is_shown = players > 1 || (waits && party.pass.is_some());
        let own = party.members.get(party.own).filter(|_| is_shown)?;
        Some(Self {
            name: party
                .pass
                .map_or_else(|| own.name.to_string(), |pass| pass.party_name()),
            players,
            // Nobody else can come without a pass.
            most: party.pass.map_or(players, |_| RoomPlace::COUNT),
            pass: party.pass,
        })
    }

    /// Both numbers, as Discord knows them.
    pub(super) fn size(&self) -> [i32; 2] {
        [self.players, self.most].map(|count| i32::try_from(count).unwrap_or(i32::MAX))
    }
}

#[cfg(test)]
mod tests {
    use capsule_network::account::PublicKey;
    use capsule_network::party::{MemberNote, MemberState, PartyMember, PartyWord};

    use super::*;

    fn party(names: &[&str], word: Option<PartyWord>) -> PartyState {
        let host = PublicKey::new([0; PublicKey::BYTES]);
        let members = names.iter().map(|name| PartyMember {
            key: host,
            name: name.parse().expect("a name"),
            state: MemberState::Ready,
            note: MemberNote::default(),
            trip: None,
        });
        PartyState {
            members: members.collect(),
            pass: word.map(|word| PartyPass { host, word }),
            ..PartyState::default()
        }
    }

    #[test]
    fn a_player_alone_is_no_party() {
        assert_eq!(CardParty::here("here", 0, 4), None);
        assert_eq!(CardParty::here("here", 1, 4), None);
        let here = CardParty::here("here", 2, 4).expect("a party");
        assert_eq!((here.size(), here.pass), ([2, 4], None));
    }

    #[test]
    fn others_can_come_into_a_party_that_has_a_pass() {
        let word = Some(PartyWord::draw());
        assert_eq!(CardParty::online(&party(&["Kou"], word), false), None);
        let waits = CardParty::online(&party(&["Kou"], word), true).expect("a party");
        assert_eq!(waits.size(), [1, 16]);
        let plays = CardParty::online(&party(&["Kou", "Mana"], word), false).expect("a party");
        assert_eq!(plays.size(), [2, 16]);
        assert_eq!((&plays.name, plays.pass), (&waits.name, waits.pass));
        assert!(plays.pass.is_some());

        assert_eq!(CardParty::online(&party(&["Kou"], None), true), None);
        let duel = CardParty::online(&party(&["Kou", "Mana"], None), false).expect("a party");
        assert_eq!((duel.size(), duel.pass), ([2, 2], None));
    }
}
