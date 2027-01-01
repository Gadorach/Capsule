use serde::{Deserialize, Serialize};

use super::{FriendMessage, Greeting, GuestMessage, HostMessage, MessageError, SharedData, WireMessage};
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

impl PeerMessage {
    /// One complete ordered message, with the same little-endian byte count
    /// as the stream used by the desktop peer connection.
    ///
    /// # Errors
    /// Fails if serialization fails or the message exceeds its limit.
    pub fn framed(&self) -> Result<Vec<u8>, MessageError> {
        let mut frame = postcard::to_extend(self, vec![0; 4]).map_err(MessageError::Unreadable)?;
        let length = frame.len() - 4;
        super::wire::check(length, self.longest())?;
        frame[..4].copy_from_slice(&(length as u32).to_le_bytes());
        Ok(frame)
    }

    /// Read exactly one frame supplied by the transport. The sender must
    /// be authenticated separately before using any of its contents.
    ///
    /// # Errors
    /// Rejects truncated, oversized or concatenated messages.
    pub fn from_frame(frame: &[u8]) -> Result<Self, MessageError> {
        let invalid = || MessageError::Unreadable(postcard::Error::DeserializeBadEncoding);
        let (prefix, bytes) = frame.split_first_chunk::<4>().ok_or_else(invalid)?;
        let length = u32::from_le_bytes(*prefix) as usize;
        super::wire::check(length, Self::LONGEST)?;
        if bytes.len() != length {
            return Err(invalid());
        }
        let (message, tail) = postcard::take_from_bytes::<Self>(bytes).map_err(MessageError::Unreadable)?;
        if !tail.is_empty() {
            return Err(invalid());
        }
        super::wire::check(length, message.longest())?;
        Ok(message)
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
    fn reliable_frames_match_the_desktop_stream_and_need_exactly_one_message() {
        for message in [
            PeerMessage::Guest(GuestMessage::Ready(true)),
            PeerMessage::Host(HostMessage::PastTold),
            PeerMessage::Host(HostMessage::Brought {
                place: RoomPlace::HOST,
                data: SharedData::pack(&[8; 1024]).unwrap(),
            }),
        ] {
            let payload = written(&message).unwrap();
            let mut frame = message.framed().unwrap();
            assert_eq!(frame[..4], (payload.len() as u32).to_le_bytes());
            assert_eq!(frame[4..], payload);
            assert_eq!(PeerMessage::from_frame(&frame), Ok(message));
            for n in 0..frame.len() {
                assert!(PeerMessage::from_frame(&frame[..n]).is_err());
            }
            frame.push(0);
            assert!(PeerMessage::from_frame(&frame).is_err());
            frame[..4].copy_from_slice(&(payload.len() as u32 + 1).to_le_bytes());
            assert!(PeerMessage::from_frame(&frame).is_err());
        }
        assert!(matches!(
            PeerMessage::from_frame(&u32::MAX.to_le_bytes()),
            Err(MessageError::TooLong { .. })
        ));
    }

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
            word: "ab".repeat(PartyWord::BYTES).parse().unwrap(),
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
