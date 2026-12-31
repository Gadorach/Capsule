//! What the players show each other, who may come into their parties and whom they send away.

use std::time::Duration;

use super::duels::meet;
use super::tested_players::{HOUSE, LATER, NAMES, TestedPlayers, fingerprint, id, name, occupation};
use crate::fingerprint::Difference;
use crate::hub::PlayerOrder;
use crate::message::Refusal;
use crate::party::{MemberNote, PublicParty};

/// Time in which nothing that waits for its turn is left.
const SOON: Duration = Duration::from_millis(300);

fn note(text: &str) -> MemberNote {
    text.parse().expect("a note")
}

fn shows(text: &str) -> PlayerOrder {
    PlayerOrder::ShowNote(note(text))
}

fn join(friend: usize) -> PlayerOrder {
    PlayerOrder::Join(name(NAMES[friend]))
}

fn invite(friend: usize) -> PlayerOrder {
    PlayerOrder::Invite(name(NAMES[friend]))
}

fn expel(other: usize) -> PlayerOrder {
    PlayerOrder::Expel(name(NAMES[other]))
}

/// The players of a server, or of no server.
fn everywhere() -> [TestedPlayers; 2] {
    [TestedPlayers::new(), TestedPlayers::with_house()]
}

/// What a player sees of what the others show.
fn seen(tested: &TestedPlayers, place: usize) -> Vec<&str> {
    let members = tested.player(place).party.members.iter();
    members.map(|member| member.note.as_str()).collect()
}

/// The first players and their number in each party that a player finds.
fn found(tested: &mut TestedPlayers, place: usize) -> Vec<(String, usize)> {
    tested.obey(place, PlayerOrder::AskParties);
    let parties = tested.player(place).parties.iter().flatten();
    parties
        .map(|party| (party.first.to_string(), party.players))
        .collect()
}

fn found_first(tested: &mut TestedPlayers, place: usize) -> PublicParty {
    tested.obey(place, PlayerOrder::AskParties);
    let parties = tested.player(place).parties.as_ref().expect("the parties");
    parties.first().expect("a party").clone()
}

#[test]
fn everybody_sees_what_each_player_shows() {
    for tested in everywhere() {
        let mut tested = tested.befriended(3);
        tested.obey(1, shows("one"));
        tested.obey(1, join(0));
        // It comes with the player.
        assert_eq!(seen(&tested, 0), ["", "one"]);
        tested.obey(0, shows("zero"));
        tested.obey(1, shows("two"));
        tested.obey(2, join(1));
        for place in 0..3 {
            assert_eq!(seen(&tested, place), ["zero", "two", ""]);
        }
        // The player shows the same thing wherever they go.
        tested.obey(1, PlayerOrder::LeaveParty);
        assert_eq!(seen(&tested, 1), ["two"]);
        assert_eq!(seen(&tested, 2), ["zero", ""]);
        tested.obey(1, shows(""));
        assert_eq!(seen(&tested, 1), [""]);
    }
}

#[test]
fn what_is_shown_too_often_is_told_once() {
    for tested in everywhere() {
        let mut tested = tested.together(2);
        tested.obey(1, shows("first"));
        assert_eq!(seen(&tested, 0), ["", "first"]);
        // A player who never stops is still listened to.
        for number in 0..1100 {
            let hub = &mut tested.players.get_mut(&1).expect("a player").hub;
            hub.obey(shows(&number.to_string()), tested.now);
            tested.wait(Duration::from_millis(1));
        }
        assert_ne!(seen(&tested, 0), ["", "1099"]);
        tested.wait(SOON);
        tested.wait(SOON);
        assert_eq!(seen(&tested, 0), ["", "1099"]);
    }
}

#[test]
fn what_changes_while_a_player_comes_is_told() {
    let mut tested = TestedPlayers::of_friends(2);
    let now = tested.now;
    let hub = &mut tested.players.get_mut(&1).expect("a player").hub;
    hub.obey(join(0), now);
    let knocks = hub.take_letters();
    // It is told to the party that the player is about to leave.
    hub.obey(shows("late"), now);
    hub.follow_time(now);
    let hub = &mut tested.players.get_mut(&0).expect("a player").hub;
    for (_, knock) in knocks {
        hub.hear(id(1), knock, now).expect("a knock");
    }
    tested.settle();
    assert_eq!(seen(&tested, 0), ["", ""]);
    tested.wait(SOON);
    assert_eq!(seen(&tested, 0), ["", "late"]);
}

#[test]
fn everybody_may_come_into_a_public_party() {
    let mut tested = TestedPlayers::with_house();
    (0..4).for_each(|place| tested.come(place));
    assert_eq!(found(&mut tested, 2), []);
    tested.obey(0, shows("a map"));
    tested.obey(0, PlayerOrder::ShowParty(true));
    assert!(tested.player(0).party.is_public());
    let party = found_first(&mut tested, 1);
    assert_eq!((party.note.as_str(), party.most), ("a map", 16));
    assert!(party.difference.is_none() && !party.is_open);
    assert_ne!(Some(party.pass), tested.player(0).party.pass);
    // Nobody finds the party where they are.
    assert_eq!(found(&mut tested, 0), []);
    tested.obey(1, PlayerOrder::UsePass(party.pass));
    tested.obey(1, PlayerOrder::UsePass(party.pass));
    assert_eq!(tested.members(0).len(), 2);
    assert_eq!(tested.refusal(1), None);
    assert_eq!(found(&mut tested, 1), []);
    // Only the first one chooses, and the choice stays with the party.
    tested.obey(1, PlayerOrder::ShowParty(false));
    assert_eq!(found(&mut tested, 2), [("Kou".to_owned(), 2)]);
    tested.obey(0, PlayerOrder::LeaveParty);
    assert!(!tested.player(0).party.is_public());
    assert_eq!(found(&mut tested, 2), [("Mana".to_owned(), 1)]);
    // What let everybody in is of no use afterwards, even if everybody may come again.
    tested.obey(1, PlayerOrder::ShowParty(false));
    assert_eq!(found(&mut tested, 2), []);
    for is_public in [false, true] {
        tested.obey(1, PlayerOrder::ShowParty(is_public));
        tested.obey(2, PlayerOrder::UsePass(party.pass));
        assert_eq!(tested.refusal(2), Some(Refusal::GoneParty));
    }
    let pass = tested.player(1).party.pass.expect("a pass");
    tested.obey(2, PlayerOrder::UsePass(pass));
    assert_eq!(tested.members(1).len(), 2);
}

#[test]
fn the_newest_parties_with_a_place_are_found_first() {
    let mut tested = TestedPlayers::with_house().together(15);
    tested.obey(0, PlayerOrder::ShowParty(true));
    tested.come(15);
    tested.obey(15, PlayerOrder::ShowParty(true));
    tested.come_with(16, fingerprint(2));
    assert_eq!(
        found(&mut tested, 16),
        [("Kate".to_owned(), 1), ("Kou".to_owned(), 15)]
    );
    let party = found_first(&mut tested, 16);
    assert_eq!(party.difference, Some(Difference::Content));
    tested.obey(16, PlayerOrder::UsePass(party.pass));
    assert!(matches!(tested.refusal(16), Some(Refusal::OtherGame(_))));
    let pass = tested.player(0).party.public_pass.expect("a public party");
    tested.obey(15, PlayerOrder::UsePass(pass));
    assert_eq!(tested.members(0).len(), 16);
    assert_eq!(found(&mut tested, 16), []);
}

#[test]
fn a_new_party_can_be_public_from_the_start() {
    let mut tested = TestedPlayers::with_house().together(2);
    let now = tested.now;
    let hub = &mut tested.players.get_mut(&1).expect("a player").hub;
    hub.obey(PlayerOrder::LeaveParty, now);
    hub.obey(PlayerOrder::ShowParty(true), now);
    tested.settle();
    assert!(tested.player(1).party.is_public() && !tested.player(0).party.is_public());
    // Those who come into another party have not chosen it.
    tested.obey(1, join(0));
    assert!(!tested.player(1).party.is_public());
}

#[test]
fn nothing_is_public_without_a_server() {
    let mut tested = TestedPlayers::new().together(2);
    tested.obey(0, PlayerOrder::ShowParty(true));
    tested.obey(0, PlayerOrder::AskParties);
    assert!(!tested.player(0).party.is_public());
    assert_eq!(tested.player(0).parties, None);
    // The parties are not known any more once the server is gone.
    let mut tested = TestedPlayers::with_house().together(2);
    tested.obey(0, PlayerOrder::AskParties);
    assert_eq!(tested.player(0).parties, Some(Vec::new()));
    tested.stop_house();
    assert_eq!(tested.player(0).parties, None);
}

#[test]
fn nobody_comes_into_a_duel_through_a_public_party() {
    let mut tested = TestedPlayers::with_house();
    (0..3).for_each(|place| tested.come(place));
    tested.obey(0, PlayerOrder::ShowParty(true));
    let party = found_first(&mut tested, 2);
    tested.obey(0, meet(1, true));
    assert_eq!(found(&mut tested, 2), []);
    tested.obey(2, PlayerOrder::UsePass(party.pass));
    assert_eq!(tested.refusal(2), Some(Refusal::GoneParty));
}

#[test]
fn whoever_is_sent_away_only_comes_back_when_the_first_player_invites_them() {
    for tested in everywhere() {
        let mut tested = tested.befriended(4);
        tested.obey(1, join(0));
        tested.obey(2, join(0));
        // Only the first one sends somebody away.
        tested.obey(1, expel(2));
        assert_eq!(tested.members(0).len(), 3);
        tested.obey(0, expel(2));
        assert_eq!(tested.refusal(2), Some(Refusal::Expelled));
        assert_eq!((tested.members(0).len(), tested.members(2).len()), (2, 1));
        for friend in 0..2 {
            tested.obey(2, join(friend));
            assert_eq!(tested.refusal(2), Some(Refusal::Expelled));
        }
        // Nobody else can let them in.
        tested.obey(1, invite(2));
        tested.obey(2, join(1));
        assert_eq!(tested.refusal(2), Some(Refusal::Expelled));
        tested.obey(0, invite(2));
        tested.obey(2, join(0));
        assert_eq!(tested.refusal(2), None);
        assert_eq!(tested.members(0).len(), 3);
        // Nobody sends themselves away, nor somebody who is not there.
        tested.obey(0, expel(0));
        tested.obey(0, expel(3));
        assert_eq!(tested.members(0).len(), 3);
    }
}

#[test]
fn whoever_is_sent_away_does_not_find_the_party() {
    let mut tested = TestedPlayers::with_house().together(2);
    tested.obey(0, PlayerOrder::ShowParty(true));
    let pass = tested.player(0).party.public_pass.expect("a public party");
    tested.obey(0, expel(1));
    assert_eq!(tested.refusal(1), Some(Refusal::Expelled));
    assert_eq!(found(&mut tested, 1), []);
    tested.obey(1, PlayerOrder::UsePass(pass));
    assert_eq!(tested.refusal(1), Some(Refusal::Expelled));
    // They have a party of their own that the server keeps.
    let own = tested.player(1).party.pass.expect("a pass");
    assert_eq!(own.host, HOUSE);
}

#[test]
fn whoever_is_sent_away_leaves_the_game() {
    for tested in everywhere() {
        let mut tested = tested.about_to_play(3);
        assert!((0..3).all(|place| tested.player(place).game.is_some()));
        tested.obey(0, expel(1));
        assert!(tested.heard(1).is_err());
        assert_eq!(tested.members(1).len(), 1);
        assert_eq!(tested.members(2).len(), 2);
    }
}

#[test]
fn the_others_are_told_how_far_somebody_is_when_it_changes() {
    for (host, tested) in [id(0), HOUSE].into_iter().zip(everywhere()) {
        let is_kept_by_player = host == id(0);
        let mut tested = tested.together(2);
        let trips = |tested: &TestedPlayers| {
            let members = tested.player(1).party.members.iter();
            members.map(|member| member.trip).collect::<Vec<_>>()
        };
        let own = is_kept_by_player.then_some(0);
        assert_eq!(trips(&tested), [own, None]);
        let measure = |tested: &mut TestedPlayers, milliseconds| {
            let round_trip = Duration::from_millis(milliseconds);
            match &mut tested.house {
                Some(house) => house.measure(&id(1), round_trip),
                None => {
                    let hub = &mut tested.players.get_mut(&0).expect("a player").hub;
                    hub.measure(&id(1), round_trip);
                }
            }
        };
        measure(&mut tested, 42);
        tested.settle();
        assert_eq!(trips(&tested), [own, Some(42)]);
        measure(&mut tested, 80);
        tested.wait(LATER);
        assert_eq!(trips(&tested), [own, Some(42)]);
        tested.wait(LATER * 5);
        assert_eq!(trips(&tested), [own, Some(80)]);
        measure(&mut tested, 84);
        tested.wait(LATER * 5);
        assert_eq!(trips(&tested), [own, Some(80)]);
    }
}

#[test]
fn a_player_who_waits_shows_the_same_thing() {
    let mut tested = TestedPlayers::with_house();
    tested.come(0);
    tested.obey(0, shows("zero"));
    tested.stop_house();
    tested.obey(0, PlayerOrder::Occupy(occupation(true)));
    assert_eq!(seen(&tested, 0), ["zero"]);
}
