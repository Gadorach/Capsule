//! Players whose parties are kept by the server, and go on without whoever has gathered them.

use std::time::Duration;

use super::duels::meet;
use super::games::{data, frame, played, started};
use super::tested_players::{HOUSE, LATER, NAMES, TICK, TestedPlayers, fingerprint, id, name, occupation};
use crate::game::GameNews;
use crate::hub::{PartyHouse, PlayerOrder};
use crate::message::{GamePast, Refusal};
use crate::party::MemberState::{Away, Playing, Ready};
use crate::party::PartyPass;
use crate::room::{PlacePast, RoomPlace};

fn join(friend: usize) -> PlayerOrder {
    PlayerOrder::Join(name(NAMES[friend]))
}

fn pass(tested: &TestedPlayers, place: usize) -> PartyPass {
    let pass = tested.player(place).party.pass;
    pass.expect("a party others can come into")
}

/// The ranks of some players in their parties.
fn ranks(tested: &TestedPlayers, places: &[usize]) -> Vec<usize> {
    let ranks = places.iter().map(|place| tested.player(*place).party.own);
    ranks.collect()
}

#[test]
fn a_party_goes_on_without_whoever_has_gathered_it() {
    let mut tested = TestedPlayers::with_house().together(3);
    assert_eq!(ranks(&tested, &[0, 1, 2]), [0, 1, 2]);
    assert!((0..3).all(|place| pass(&tested, place).host == HOUSE));
    // Only the first one starts.
    tested.obey(1, PlayerOrder::Start);
    assert!(tested.player(1).game.is_none());
    tested.obey(0, PlayerOrder::LeaveParty);
    assert_eq!(tested.members(0), [("Kou", Ready)]);
    assert_eq!(tested.members(2), [("Mana", Ready), ("Kakeru", Ready)]);
    assert_eq!(ranks(&tested, &[1, 2]), [0, 1]);
    assert_ne!(pass(&tested, 0), pass(&tested, 1));
    let friend = tested
        .friend(0, "Mana")
        .and_then(|friend| friend.presence.clone());
    let presence = friend.expect("a friend who is online");
    assert_eq!((presence.party, presence.is_together), (2, false));
    // The computer of the first one goes off.
    tested.obey(0, join(1));
    tested.go(1);
    assert_eq!(tested.members(0), [("Kakeru", Ready), ("Kou", Ready)]);
    tested.obey(2, PlayerOrder::Start);
    assert!(tested.player(0).game.is_some() && tested.player(2).game.is_some());
}

#[test]
fn a_player_goes_from_a_party_to_another_one() {
    let mut tested = TestedPlayers::with_house().befriended(4);
    tested.obey(1, join(0));
    tested.obey(2, join(3));
    tested.obey(2, join(1));
    assert_eq!(tested.members(3), [("Sho", Away)]);
    assert_eq!(tested.members(0).len(), 3);
    assert_eq!(ranks(&tested, &[0, 1, 2]), [0, 1, 2]);
    // They wait to play before the server has told them that they are in.
    let now = tested.now;
    let hub = &mut tested.players.get_mut(&3).expect("a player").hub;
    hub.obey(join(0), now);
    hub.obey(PlayerOrder::Occupy(occupation(true)), now);
    tested.settle();
    assert_eq!(tested.members(0)[3], ("Sho", Ready));
}

#[test]
fn whoever_has_the_pass_of_a_party_goes_into_it() {
    let mut tested = TestedPlayers::with_house();
    (0..3).for_each(|place| tested.come(place));
    // The server knows the names by itself.
    tested.directory = None;
    let pass = pass(&tested, 0);
    tested.obey(1, PlayerOrder::UsePass(pass));
    tested.obey(1, PlayerOrder::UsePass(pass));
    assert_eq!(tested.members(0), [("Kou", Away), ("Mana", Away)]);
    // It is the same party once the first one has left it.
    tested.obey(0, PlayerOrder::LeaveParty);
    tested.obey(2, PlayerOrder::UsePass(pass));
    assert_eq!(tested.members(1), [("Mana", Away), ("Kakeru", Away)]);
    tested.go(1);
    tested.go(2);
    tested.obey(0, PlayerOrder::UsePass(pass));
    assert_eq!(tested.refusal(0), Some(Refusal::GoneParty));
}

#[test]
fn a_party_of_the_server_has_sixteen_places_for_the_same_game() {
    let mut tested = TestedPlayers::with_house().together(16);
    tested.come_with(16, fingerprint(2));
    tested.make_friends(16, 0);
    tested.obey(16, join(0));
    assert_eq!(tested.refusal(16), Some(Refusal::FullParty));
    tested.obey(3, PlayerOrder::LeaveParty);
    tested.obey(16, join(0));
    let other = Refusal::OtherGame(Box::new(fingerprint(1)));
    assert_eq!(tested.refusal(16), Some(other));
    assert_eq!(tested.members(0).len(), 15);
    assert_eq!(tested.members(16), [(NAMES[16], Away)]);
}

#[test]
fn a_game_goes_on_without_the_computer_of_the_first_one() {
    let mut tested = started(TestedPlayers::with_house().about_to_play(4), 4);
    for place in 0..4 {
        tested.game(place).play(frame(1));
    }
    let past = |tick, player| GamePast {
        data: data(),
        tick,
        seats: 4,
        places: RoomPlace::all()
            .skip(player)
            .take(4 - player)
            .map(|place| (place, PlacePast::default()))
            .collect(),
    };
    tested.game(0).keep(past(1, 0));
    tested.wait(TICK);
    tested.wait(TICK);
    assert!(!tested.player(3).party.is_open);
    tested.go(0);
    for place in 1..4 {
        let heard = tested.heard(place).expect("the others");
        assert!(
            heard
                .iter()
                .any(|news| matches!(news, GameNews::Left { place, ticks: 1 } if place.index() == 0)),
            "{heard:?}"
        );
        tested.game(place).play(frame(2));
    }
    tested.wait(TICK);
    tested.wait(TICK);
    let heard = tested.heard(1).expect("the others");
    assert_eq!(played(&heard, 3), [frame(2)]);
    // The next one tells where the game can be taken up, and the one who was the first comes back.
    tested.game(1).keep(past(2, 1));
    tested.settle();
    assert!(tested.player(2).party.is_open);
    tested.come(0);
    tested.obey(0, join(2));
    tested.obey(0, PlayerOrder::Enter(true));
    assert_eq!(tested.members(1)[3], ("Kou", Playing));
    tested.game(0).bring(data());
    // What the others have played comes a part at a time.
    for _ in 0..8 {
        tested.wait(LATER);
    }
    let heard = tested.heard(0).expect("the others");
    let told = heard.iter().find_map(|news| match news {
        GameNews::Past { past, .. } => Some(past.tick),
        _ => None,
    });
    assert_eq!(told, Some(2), "{heard:?}");
    tested.game(0).arrive();
    tested.settle();
    let heard = tested.heard(3).expect("the others");
    assert!(
        heard.iter().any(|news| matches!(news, GameNews::Entered { .. })),
        "{heard:?}"
    );
}

#[test]
fn the_players_keep_their_parties_without_the_server() {
    let mut tested = started(TestedPlayers::with_house().about_to_play(2), 2);
    tested.stop_house();
    for place in 0..2 {
        assert!(tested.heard(place).is_err());
        assert_eq!(tested.members(place).len(), 1);
    }
    tested.obey(1, join(0));
    assert_eq!(pass(&tested, 1).host, id(0));
    assert_eq!(tested.members(0).len(), 2);
    // A party does not go to the server before it is over.
    tested.house = Some(PartyHouse::new(HOUSE));
    tested.wait(LATER);
    assert_eq!(pass(&tested, 0).host, id(0));
    tested.obey(0, PlayerOrder::LeaveParty);
    for place in 0..2 {
        assert_eq!(pass(&tested, place).host, HOUSE);
        assert_eq!(tested.members(place).len(), 1);
    }
}

#[test]
fn a_duel_is_kept_by_the_server_whatever_the_mods_of_the_players() {
    let mut tested = TestedPlayers::with_house();
    tested.come(0);
    tested.come_with(1, fingerprint(2));
    for place in 0..2 {
        tested.obey(place, PlayerOrder::Occupy(occupation(true)));
    }
    tested.obey(1, meet(0, false));
    tested.obey(0, meet(1, true));
    for _ in 0..3 {
        tested.wait(LATER);
    }
    assert_eq!(tested.members(1), [("Kou", Playing), ("Mana", Playing)]);
    assert_eq!(tested.player(0).party.pass, None);
    let mut tested = started(tested, 2);
    // Whoever goes away loses, and the other one is told.
    tested.go(0);
    let heard = tested.heard(1).expect("the game");
    assert!(matches!(heard.last(), Some(GameNews::Left { .. })), "{heard:?}");
    tested.wait(Duration::from_secs(1));
    assert_eq!(tested.members(1), [("Mana", Playing)]);
}
