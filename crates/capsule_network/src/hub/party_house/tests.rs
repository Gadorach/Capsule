use std::collections::BTreeMap;
use std::time::Duration;

use super::PartyHouse;
use crate::account::{PlayerName, PublicKey};
use crate::exchange::InputRun;
use crate::fingerprint::Fingerprint;
use crate::hub::{AllowanceRule, PeerFault};
use crate::message::{
    FriendMessage, GuestMessage, GuestUpdate, HostMessage, HostUpdate, PeerMessage, PeerUpdate,
};
use crate::party::{MemberNote, PublicParty};
use crate::room::{GameNumber, RoomPlace};

const NOW: Duration = Duration::from_secs(100);

fn id(player: u8) -> PublicKey {
    PublicKey::new([player; PublicKey::BYTES])
}

/// A server where a player is.
fn house() -> PartyHouse {
    let mut house = PartyHouse::new(id(0));
    let name: PlayerName = "Kou".parse().expect("a name");
    house.enter(id(1), name);
    let letters = house.take_letters();
    assert_eq!(letters, [(id(1), PeerMessage::Host(HostMessage::Here))]);
    house
}

#[test]
fn nobody_is_heard_who_has_not_come_in() {
    let mut house = house();
    let ready = || PeerMessage::Guest(GuestMessage::Ready(true));
    assert_eq!(house.hear(id(2), ready(), NOW), Err(PeerFault::OutOfPlace));
    house.leave(&id(1));
    assert_eq!(house.hear(id(1), ready(), NOW), Err(PeerFault::OutOfPlace));
}

#[test]
fn a_player_only_says_what_is_said_to_a_server() {
    let mut house = house();
    for message in [
        PeerMessage::Friend(FriendMessage::Unfriend),
        PeerMessage::Host(HostMessage::Over),
    ] {
        assert_eq!(house.hear(id(1), message, NOW), Err(PeerFault::OutOfPlace));
    }
    let told = PeerUpdate::Host(HostUpdate {
        game: GameNumber::default(),
        entrances: 0,
        heard: 0,
        others: BTreeMap::new(),
    });
    assert_eq!(house.follow(&id(1), told), Err(PeerFault::OutOfPlace));
    // What comes too late from a party that is over is nothing.
    let late = PeerUpdate::Guest(GuestUpdate {
        own: InputRun::default(),
        heard: [0; RoomPlace::COUNT],
        ..GuestUpdate::default()
    });
    assert_eq!(house.follow(&id(1), late), Ok(()));
    assert_eq!(
        house.hear(id(1), PeerMessage::Guest(GuestMessage::Start), NOW),
        Ok(())
    );
    assert!(house.take_letters().is_empty() && !house.is_playing());
}

fn fingerprint() -> Box<Fingerprint> {
    Box::new(Fingerprint {
        version: "0.1.0".parse().expect("a label"),
        sources: 1,
        disc: "1a2b3c4d".parse().expect("a label"),
        content: 1,
    })
}

#[test]
fn a_player_is_told_of_some_parties_from_time_to_time() {
    let mut house = house();
    let mut says = |player, message| {
        let heard = house.hear(player, PeerMessage::Guest(message), NOW);
        heard.expect("something that has a meaning");
        house.take_letters()
    };
    let gather = |note: &str| GuestMessage::Gather {
        fingerprint: fingerprint(),
        is_ready: true,
        note: note.parse::<MemberNote>().expect("a note"),
    };
    let ask = || GuestMessage::AskParties(fingerprint());
    // They find nothing before they have a party.
    assert_eq!(
        says(id(1), ask())[0].1,
        PeerMessage::Host(HostMessage::Parties(Vec::new()))
    );
    let answers = (0..20).filter(|_| !says(id(1), ask()).is_empty()).count();
    assert_eq!(answers, AllowanceRule::SEARCH.most as usize - 1);

    let mut house = self::house();
    let most = u8::try_from(PublicParty::MOST).expect("a few parties");
    for player in 2..most + 4 {
        house.enter(id(player), "Mana".parse().expect("a name"));
        for message in [gather(&player.to_string()), GuestMessage::Show(true)] {
            let heard = house.hear(id(player), PeerMessage::Guest(message), NOW);
            heard.expect("something that has a meaning");
        }
    }
    house.take_letters();
    let heard = house.hear(id(1), PeerMessage::Guest(ask()), NOW);
    heard.expect("something that has a meaning");
    let letters = house.take_letters();
    let [(_, PeerMessage::Host(HostMessage::Parties(parties)))] = &letters[..] else {
        panic!("{letters:?}");
    };
    assert_eq!(parties.len(), PublicParty::MOST);
    assert_eq!(parties[0].note.as_str(), (most + 3).to_string());
}

#[test]
fn a_player_who_talks_without_end_is_not_listened_to() {
    let mut house = house();
    let mut says = || house.hear(id(1), PeerMessage::Guest(GuestMessage::Leave), NOW);
    let count = (0..1000).take_while(|_| says().is_ok()).count();
    assert!((10..1000).contains(&count));
    assert_eq!(says(), Err(PeerFault::Talkative));
}
