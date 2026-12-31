use serde::{Deserialize, Serialize};

use super::{FriendMessage, Greeting, GuestMessage, HostMessage, SharedData, WireMessage};
use crate::party::{MemberNote, PublicParty};
use crate::room::RoomPlace;

/// Most bytes of a message that carries no shared data.
const LONGEST_TALK: usize = 32 * 1024;
/// Bytes a message adds around what it carries, which are the most when somebody comes late.
const WRAPPING: usize = 256;
/// Most bytes that tell of somebody or of a party, with a note.
const LONGEST_ENTRY: usize = MemberNote::LONGEST + WRAPPING;
/// Most bytes that tell who is in a party.
const LONGEST_PARTY: usize = RoomPlace::COUNT * LONGEST_ENTRY + WRAPPING;
/// Most bytes that tell which parties everybody may come into.
const LONGEST_PARTIES: usize = PublicParty::MOST * LONGEST_ENTRY + WRAPPING;

const _: () = assert!(
    LONGEST_PARTY <= PeerMessage::LONGEST && LONGEST_PARTIES <= PeerMessage::LONGEST,
    "no message is longer than shared data"
);

/// What a computer tells another one, which always comes, in the order it was sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PeerMessage {
    /// Who the player is, which comes before anything else.
    Greeting(Box<Greeting>),
    /// Something that two players tell each other.
    Friend(FriendMessage),
    /// Something that is told to the computer that keeps the party.
    Guest(GuestMessage),
    /// Something that this computer tells to those of the party.
    Host(HostMessage),
}

impl WireMessage for PeerMessage {
    const LONGEST: usize = SharedData::LONGEST_PACKED + WRAPPING;

    fn longest(&self) -> usize {
        match self {
            Self::Guest(GuestMessage::Bring { .. } | GuestMessage::Keep { .. })
            | Self::Host(HostMessage::Brought { .. } | HostMessage::Past { .. } | HostMessage::Log { .. }) => {
                Self::LONGEST
            }
            Self::Host(HostMessage::Party(_)) => LONGEST_PARTY,
            Self::Host(HostMessage::Parties(_)) => LONGEST_PARTIES,
            Self::Greeting(_) | Self::Friend(_) | Self::Guest(_) | Self::Host(_) => LONGEST_TALK,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::account::PublicKey;
    use crate::fingerprint::{Difference, Label};
    use crate::message::{read, written};
    use crate::party::{MemberState, PartyMember, PartyPass, PartyState, PartyWord};
    use crate::room::GameNumber;

    #[test]
    fn only_shared_data_is_long() {
        let data = SharedData::try_from(vec![0; SharedData::LONGEST_PACKED]).expect("some data");
        let game = GameNumber::default();
        let message = PeerMessage::Guest(GuestMessage::Bring { game, data });
        let bytes = written(&message).expect("a message that is not too long");
        assert!(bytes.len() > LONGEST_TALK);
        assert_eq!(read::<PeerMessage>(&bytes), Ok(message));
        assert!(read::<PeerMessage>(&vec![0; PeerMessage::LONGEST + 1]).is_err());
        assert_eq!(
            PeerMessage::Friend(FriendMessage::Unfriend).longest(),
            LONGEST_TALK
        );
    }

    #[test]
    fn everybody_can_have_the_longest_note() {
        let note: MemberNote = "a".repeat(MemberNote::LONGEST).parse().expect("a note");
        // The letters that take the most bytes.
        let name = "\u{20000}".repeat(16).parse().expect("a name");
        let pass = PartyPass {
            host: PublicKey::new([u8::MAX; PublicKey::BYTES]),
            word: PartyWord::draw(),
        };
        let member = PartyMember {
            key: pass.host,
            name,
            state: MemberState::Playing,
            note,
            trip: Some(u16::MAX),
        };
        let theirs: Label = "a".repeat(Label::LONGEST).parse().expect("a label");
        let party = PublicParty {
            pass,
            first: member.name.clone(),
            players: RoomPlace::COUNT,
            most: RoomPlace::COUNT,
            is_open: true,
            note: member.note.clone(),
            difference: Some(Difference::Disc { theirs }),
        };
        let state = PartyState {
            members: vec![member; RoomPlace::COUNT],
            own: RoomPlace::COUNT - 1,
            is_open: true,
            pass: Some(pass),
            public_pass: Some(pass),
        };
        let parties = vec![party; PublicParty::MOST];
        for message in [HostMessage::Party(state), HostMessage::Parties(parties)] {
            let message = PeerMessage::Host(message);
            let bytes = written(&message).expect("a message that is not too long");
            assert_eq!(read::<PeerMessage>(&bytes), Ok(message));
        }
    }
}
