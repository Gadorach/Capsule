//! Players who become friends, see each other and part.

use super::tested_players::{NAMES, TestedPlayers, id, name, occupation};
use crate::friend::{FriendBook, FriendTie};
use crate::hub::AllowanceRule;
use crate::hub::player_hub::VISIT_TIME;
use crate::hub::{PeerFault, PlayerOrder};
use crate::message::{FriendMessage, Greeting, PeerMessage, Refusal};

fn befriend(friend: usize) -> PlayerOrder {
    PlayerOrder::Befriend(name(NAMES[friend]))
}

fn tie(tested: &TestedPlayers, place: usize, friend: usize) -> Option<FriendTie> {
    tested.friend(place, NAMES[friend]).map(|friend| friend.tie)
}

fn is_seen(tested: &TestedPlayers, place: usize, friend: usize) -> bool {
    let friend = tested.friend(place, NAMES[friend]);
    friend.is_some_and(|friend| friend.presence.is_some())
}

#[test]
fn friends_see_what_each_other_do() {
    let mut tested = TestedPlayers::new();
    tested.come(0);
    tested.come(1);
    tested.obey(0, befriend(1));
    // Nobody sees what a stranger does.
    assert_eq!(tie(&tested, 0, 1), Some(FriendTie::Asked));
    assert_eq!(tie(&tested, 1, 0), Some(FriendTie::Asks));
    assert!(!is_seen(&tested, 0, 1) && !is_seen(&tested, 1, 0));
    tested.obey(1, befriend(0));
    let presence = tested
        .friend(0, "Mana")
        .and_then(|friend| friend.presence.clone());
    let presence = presence.expect("a friend who is online");
    assert_eq!((presence.activity.as_str(), presence.party), ("menus", 1));
    assert!(!presence.is_together);
    tested.obey(1, PlayerOrder::Occupy(occupation(true)));
    let presence = tested
        .friend(0, "Mana")
        .and_then(|friend| friend.presence.clone());
    assert_eq!(presence.expect("a friend").activity.as_str(), "party");
    tested.go(1);
    assert_eq!(tie(&tested, 0, 1), Some(FriendTie::Friend));
    assert!(!is_seen(&tested, 0, 1));
    tested.come(1);
    assert!(is_seen(&tested, 0, 1) && is_seen(&tested, 1, 0));
}

#[test]
fn players_who_ask_each_other_at_once_are_friends() {
    // The directory answers one of them late, first about the name they have written or about who asks.
    for is_reversed in [false, true] {
        let mut tested = TestedPlayers::new();
        tested.come(0);
        tested.come(1);
        tested.awaiting = Some((1, Vec::new()));
        tested.obey(1, befriend(0));
        tested.obey(0, befriend(1));
        assert_eq!(tie(&tested, 0, 1), Some(FriendTie::Asked));
        let (_, mut awaited) = tested.awaiting.take().expect("what is awaited");
        assert_eq!(awaited.len(), 2);
        if is_reversed {
            awaited.reverse();
        }
        for lookup in awaited {
            tested.answer(1, lookup);
            tested.settle();
        }
        assert!(is_seen(&tested, 0, 1) && is_seen(&tested, 1, 0));
    }
}

#[test]
fn a_player_who_is_away_learns_later_what_has_happened() {
    let mut tested = TestedPlayers::new();
    tested.come(0);
    tested.obey(0, befriend(1));
    assert_eq!(tie(&tested, 0, 1), Some(FriendTie::Asked));
    tested.go(0);
    tested.come(1);
    assert!(tested.player(1).friends.is_empty());
    tested.come(0);
    assert_eq!(tie(&tested, 1, 0), Some(FriendTie::Asks));
    tested.go(0);
    tested.obey(1, befriend(0));
    tested.come(0);
    assert!(is_seen(&tested, 0, 1) && is_seen(&tested, 1, 0));
    tested.go(1);
    tested.obey(0, PlayerOrder::Unfriend(name("Mana")));
    assert!(tested.player(0).friends.is_empty());
    tested.come(1);
    assert!(tested.player(1).friends.is_empty());
    // They have both learnt it, and may ask again.
    tested.obey(1, befriend(0));
    assert_eq!(tie(&tested, 0, 1), Some(FriendTie::Asks));
    tested.obey(0, PlayerOrder::Unfriend(name("Mana")));
    assert!(tested.player(1).friends.is_empty());
}

#[test]
fn a_player_finds_their_friends_again_on_another_computer() {
    let mut tested = TestedPlayers::of_friends(2);
    tested.go(0);
    tested.books.insert(0, FriendBook::default());
    tested.come(0);
    assert_eq!(tie(&tested, 0, 1), Some(FriendTie::Friend));
    assert!(is_seen(&tested, 0, 1) && is_seen(&tested, 1, 0));
    // Not those they have stopped being the friend of.
    tested.go(1);
    tested.obey(0, PlayerOrder::Unfriend(name("Mana")));
    tested.come(1);
    assert!(tested.player(0).friends.is_empty() && tested.player(1).friends.is_empty());
}

#[test]
fn nobody_is_a_friend_because_they_say_so() {
    let mut tested = TestedPlayers::new();
    tested.come(0);
    let vow = tested.come_and_vow(1, 0);
    let greeting = Greeting {
        name: name("Mana"),
        tie: Some(FriendTie::Friend),
        vow: Some(vow),
        // This is what they have said, not what this player has.
        given: Some(vow),
    };
    let greeting = PeerMessage::Greeting(Box::new(greeting));
    let now = tested.now;
    let hub = &mut tested.players.get_mut(&0).expect("a player").hub;
    hub.hear(id(1), greeting, now).expect("a greeting");
    let letters = hub.take_letters();
    assert_eq!(letters, [(id(1), PeerMessage::Friend(FriendMessage::Unfriend))]);
    tested.settle();
    assert!(tested.player(0).friends.is_empty());
}

#[test]
fn nobody_asks_under_the_name_of_somebody_else() {
    let mut tested = TestedPlayers::new();
    let records = tested.directory.as_mut().expect("some names");
    let theirs = records[&name("Kou").folded()];
    // The name of the first player is the one of somebody else.
    records.insert(name("Kou").folded(), records[&name("Sho").folded()]);
    tested.come(0);
    tested.come(1);
    tested.obey(0, befriend(1));
    assert!(tested.player(1).friends.is_empty());
    let records = tested.directory.as_mut().expect("some names");
    records.insert(name("Kou").folded(), theirs);
    tested.go(0);
    tested.come(0);
    assert_eq!(tie(&tested, 1, 0), Some(FriendTie::Asks));
}

#[test]
fn a_player_learns_why_nobody_is_asked() {
    let mut tested = TestedPlayers::new();
    tested.come(0);
    tested.obey(0, PlayerOrder::Befriend(name("Nobody")));
    assert_eq!(tested.refusal(0), Some(Refusal::UnknownPlayer));
    tested.obey(0, PlayerOrder::Befriend(name("KOU")));
    assert_eq!(tested.refusal(0), Some(Refusal::OwnName));
    tested.directory = None;
    tested.obey(0, befriend(1));
    assert_eq!(tested.refusal(0), Some(Refusal::NoAnswer));
    assert!(tested.player(0).friends.is_empty());
}

#[test]
fn a_computer_does_not_say_anything_at_any_time() {
    let mut tested = TestedPlayers::of_friends(2);
    let now = tested.now;
    let hub = &mut tested.players.get_mut(&0).expect("a player").hub;
    let unfriend = || PeerMessage::Friend(FriendMessage::Unfriend);
    assert_eq!(hub.hear(id(2), unfriend(), now), Err(PeerFault::OutOfPlace));
    let greeting = hub.greeting(&id(1));
    assert_eq!(hub.hear(id(1), greeting, now), Err(PeerFault::OutOfPlace));
    let mut heard = Ok(());
    for _ in 0..=AllowanceRule::TALK.most {
        heard = hub.hear(id(1), unfriend(), now);
    }
    assert_eq!(heard, Err(PeerFault::Talkative));
}

#[test]
fn a_computer_that_is_nothing_for_the_player_does_not_stay() {
    let mut tested = TestedPlayers::of_friends(2);
    tested.come(2);
    let greeting = tested.player(2).hub.greeting(&id(0));
    let now = tested.now;
    let hub = &mut tested.players.get_mut(&0).expect("a player").hub;
    hub.hear(id(2), greeting, now).expect("a greeting");
    assert!(hub.outstayed(now + VISIT_TIME).is_empty());
    let later = now + VISIT_TIME * 2;
    assert_eq!(hub.outstayed(later), [id(2)]);
}
