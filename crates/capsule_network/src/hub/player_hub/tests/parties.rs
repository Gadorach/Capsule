//! Friends who go into the party of each other.

use super::tested_players::{NAMES, TestedPlayers, fingerprint, id, name};
use crate::hub::PlayerOrder;
use crate::message::Refusal;
use crate::party::MemberState::Away;
use crate::party::{PartyPass, PartyWord};

fn join(friend: usize) -> PlayerOrder {
    PlayerOrder::Join(name(NAMES[friend]))
}

fn invite(friend: usize) -> PlayerOrder {
    PlayerOrder::Invite(name(NAMES[friend]))
}

fn has_invited(tested: &TestedPlayers, place: usize, friend: usize) -> bool {
    let friend = tested.friend(place, NAMES[friend]);
    friend.is_some_and(|friend| friend.has_invited)
}

/// How many are in the party of a friend, and whether the player is one of them.
fn seen(tested: &TestedPlayers, place: usize, friend: usize) -> (usize, bool) {
    let friend = tested.friend(place, NAMES[friend]).expect("a friend");
    let presence = friend.presence.as_ref().expect("a friend who is online");
    (presence.party, presence.is_together)
}

#[test]
fn a_friend_who_is_invited_comes() {
    let mut tested = TestedPlayers::of_friends(3);
    tested.obey(0, invite(1));
    tested.obey(0, invite(2));
    assert!(has_invited(&tested, 1, 0) && has_invited(&tested, 2, 0));
    tested.obey(2, PlayerOrder::Decline(name("Kou")));
    assert!(!has_invited(&tested, 2, 0));
    tested.obey(1, join(0));
    assert!(!has_invited(&tested, 1, 0));
    let party = [("Kou", Away), ("Mana", Away)];
    assert_eq!(tested.members(0), party);
    assert_eq!(tested.members(1), party);
    assert_eq!((tested.player(0).party.own, tested.player(1).party.own), (0, 1));
    assert_eq!(seen(&tested, 0, 1), (2, true));
    assert_eq!(seen(&tested, 2, 1), (2, false));
    // A friend goes in without being asked, through somebody whose computer does not keep the party.
    tested.obey(2, join(1));
    assert_eq!(tested.members(2).len(), 3);
    assert_eq!(seen(&tested, 1, 2), (3, true));
    // Whoever keeps the party takes it away with them.
    tested.obey(0, PlayerOrder::LeaveParty);
    for (place, own) in NAMES.iter().enumerate().take(3) {
        assert_eq!(tested.members(place), [(*own, Away)]);
        assert_eq!(tested.player(place).party.own, 0);
    }
}

#[test]
fn a_player_goes_into_the_party_of_somebody_they_do_not_know() {
    let mut tested = TestedPlayers::of_friends(2);
    tested.come(2);
    tested.make_friends(2, 1);
    tested.obey(1, join(0));
    tested.obey(2, join(1));
    let party = [("Kou", Away), ("Mana", Away), ("Kakeru", Away)];
    for place in 0..3 {
        assert_eq!(tested.members(place), party);
        assert_eq!(tested.player(place).party.own, place);
    }
    assert!(tested.friend(2, "Kou").is_none());
    tested.obey(1, PlayerOrder::LeaveParty);
    assert_eq!(tested.members(0), [("Kou", Away), ("Kakeru", Away)]);
    assert_eq!(tested.members(1), [("Mana", Away)]);
}

#[test]
fn nobody_goes_into_the_party_of_a_stranger() {
    let mut tested = TestedPlayers::of_friends(2);
    tested.come(2);
    tested.obey(2, join(0));
    assert_eq!(tested.refusal(2), Some(Refusal::Offline));
    assert_eq!(tested.members(0).len(), 1);
}

#[test]
fn a_party_goes_with_who_keeps_it() {
    let mut tested = TestedPlayers::party(3);
    tested.go(0);
    for place in 1..3 {
        assert_eq!(tested.members(place).len(), 1);
    }
    tested.come(0);
    tested.obey(1, join(2));
    assert_eq!(tested.members(2).len(), 2);
    tested.go(1);
    assert_eq!(tested.members(2).len(), 1);
}

#[test]
fn an_invitation_goes_with_who_has_made_it() {
    let mut tested = TestedPlayers::of_friends(3);
    tested.obey(0, invite(1));
    tested.go(0);
    assert!(!has_invited(&tested, 1, 0));
    tested.obey(1, join(0));
    assert_eq!(tested.refusal(1), Some(Refusal::Offline));
    tested.obey(1, invite(0));
    assert_eq!(tested.refusal(1), Some(Refusal::Offline));
    tested.obey(1, invite(2));
    assert!(has_invited(&tested, 2, 1));
    tested.obey(2, PlayerOrder::Unfriend(name("Mana")));
    tested.obey(2, join(1));
    assert_eq!(tested.refusal(2), Some(Refusal::Offline));
}

#[test]
fn a_party_has_sixteen_places_for_the_same_game() {
    let mut tested = TestedPlayers::party(16);
    tested.come_with(16, fingerprint(2));
    tested.make_friends(16, 0);
    tested.obey(16, join(0));
    assert_eq!(tested.refusal(16), Some(Refusal::FullParty));
    tested.obey(0, invite(16));
    assert_eq!(tested.refusal(0), Some(Refusal::FullParty));
    tested.obey(3, PlayerOrder::LeaveParty);
    tested.obey(16, join(0));
    let other = Refusal::OtherGame(Box::new(fingerprint(1)));
    assert_eq!(tested.refusal(16), Some(other));
    assert_eq!(tested.members(0).len(), 15);
}

#[test]
fn a_player_does_not_wait_for_ever_for_a_party() {
    let mut tested = TestedPlayers::of_friends(2);
    let now = tested.now;
    let hub = &mut tested.players.get_mut(&0).expect("a player").hub;
    hub.obey(join(1), now);
    assert!(hub.is_urgent(&id(1)));
    // The friend never says anything.
    drop(hub.take_letters());
    tested.wait(super::super::visiting::ERRAND_TIME * 2);
    assert_eq!(tested.refusal(0), Some(Refusal::Offline));
    assert_eq!(tested.members(0).len(), 1);
}

/// The pass that a player can give of their party.
fn pass(tested: &TestedPlayers, place: usize) -> PartyPass {
    tested
        .player(place)
        .party
        .pass
        .expect("a party others can come into")
}

#[test]
fn whoever_has_the_pass_of_a_party_goes_into_it() {
    let mut tested = TestedPlayers::of_friends(2);
    tested.come(2);
    tested.obey(1, join(0));
    // Anybody of the party gives the same pass.
    let pass = pass(&tested, 1);
    assert_eq!(tested.player(0).party.pass, Some(pass));
    tested.obey(2, PlayerOrder::UsePass(pass));
    let party = [("Kou", Away), ("Mana", Away), ("Kakeru", Away)];
    for place in 0..3 {
        assert_eq!(tested.members(place), party);
    }
    assert!(tested.friend(2, "Kou").is_none() && tested.friend(0, "Kakeru").is_none());
    // Using it again changes nothing.
    tested.obey(2, PlayerOrder::UsePass(pass));
    assert_eq!(tested.members(2), party);
    assert_eq!(tested.refusal(2), None);
}

#[test]
fn a_pass_is_worth_nothing_once_the_party_is_not_there() {
    let mut tested = TestedPlayers::of_friends(2);
    tested.come(2);
    let old = pass(&tested, 0);
    tested.obey(1, join(0));
    tested.obey(0, PlayerOrder::LeaveParty);
    assert_ne!(pass(&tested, 0), old);
    tested.obey(2, PlayerOrder::UsePass(old));
    assert_eq!(tested.refusal(2), Some(Refusal::GoneParty));
    let guessed = PartyPass {
        word: PartyWord::draw(),
        ..pass(&tested, 0)
    };
    tested.obey(2, PlayerOrder::UsePass(guessed));
    assert_eq!(tested.refusal(2), Some(Refusal::GoneParty));
    // Whoever kept the party has gone into the one of a friend.
    let old = pass(&tested, 0);
    tested.obey(0, join(1));
    tested.obey(2, PlayerOrder::UsePass(old));
    assert_eq!(tested.refusal(2), Some(Refusal::GoneParty));
    assert_eq!(tested.members(2).len(), 1);
}

#[test]
fn whoever_has_a_pass_does_not_take_the_name_of_somebody_else() {
    let mut tested = TestedPlayers::new();
    tested.come(0);
    tested.come(1);
    let pass = pass(&tested, 0);
    let mut directory = tested.directory.take();
    let records = directory.as_mut().expect("a directory");
    let own = records.get(&name("Mana").folded()).cloned();
    records.remove(&name("Mana").folded());
    tested.directory = directory;
    tested.obey(1, PlayerOrder::UsePass(pass));
    assert_eq!(tested.refusal(1), Some(Refusal::NoAnswer));
    assert_eq!(tested.members(0).len(), 1);
    let records = tested.directory.as_mut().expect("a directory");
    records.insert(name("Mana").folded(), own.expect("a record"));
    tested.obey(1, PlayerOrder::UsePass(pass));
    assert_eq!(tested.members(0), [("Kou", Away), ("Mana", Away)]);
}
