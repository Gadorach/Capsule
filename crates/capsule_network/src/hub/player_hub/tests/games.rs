//! Parties that play.

use std::time::Duration;

use super::tested_players::{LATER, NAMES, TICK, TestedPlayers, id, name, occupation};
use crate::exchange::{InputBook, InputFrame, InputRun};
use crate::game::{GameNews, OthersLost};
use crate::hub::{PeerFault, PlayerOrder};
use crate::message::{GamePast, GuestMessage, GuestUpdate, PeerMessage, PeerUpdate, SharedData, StateDigest};
use crate::party::MemberState::{Playing, Ready};
use crate::room::{GameNumber, PlacePast, RoomPlace};

pub fn data() -> SharedData {
    SharedData::pack(b"a campaign").expect("some data")
}

pub fn frame(value: u8) -> InputFrame {
    InputFrame::try_from(vec![value]).expect("a tick")
}

/// Friends who play.
fn playing(count: usize) -> TestedPlayers {
    started(TestedPlayers::gathered(count), count)
}

/// Players who play once they were about to.
pub fn started(mut tested: TestedPlayers, count: usize) -> TestedPlayers {
    for place in 0..count {
        tested.game(place).bring(data());
    }
    tested.settle();
    for place in 0..count {
        let heard = tested.heard(place).expect("the others");
        assert!(
            matches!(heard.last(), Some(GameNews::Starting { .. })),
            "{heard:?}"
        );
    }
    tested
}

/// What a player has played, as another one hears it.
pub fn played(heard: &[GameNews], theirs: usize) -> Vec<InputFrame> {
    let frames = heard.iter().filter_map(|news| match news {
        GameNews::Played { place, frames } if place.index() == theirs => Some(frames.clone()),
        _ => None,
    });
    frames.flatten().collect()
}

#[test]
fn a_game_waits_for_what_everybody_brings() {
    let mut tested = TestedPlayers::of_friends(2);
    tested.obey(0, PlayerOrder::Occupy(occupation(true)));
    // Nobody plays alone, or while somebody does something else.
    tested.obey(0, PlayerOrder::Start);
    tested.obey(1, PlayerOrder::Join(name("Kou")));
    tested.obey(0, PlayerOrder::Start);
    tested.obey(1, PlayerOrder::Occupy(occupation(true)));
    // Only the first one starts.
    tested.obey(1, PlayerOrder::Start);
    assert!(tested.player(0).game.is_none() && tested.player(1).game.is_none());
    tested.obey(0, PlayerOrder::Start);
    for place in 0..2 {
        assert_eq!(tested.game(place).place().index(), place);
        assert_eq!(tested.game(place).players().len(), 2);
    }
    assert_eq!(tested.members(1), [("Kou", Playing), ("Mana", Playing)]);
    tested.game(0).bring(data());
    tested.settle();
    let heard = tested.heard(1).expect("the other");
    assert!(
        matches!(&heard[..], [GameNews::Brought { place: RoomPlace::HOST, data: brought }] if *brought == data())
    );
    assert!(tested.heard(0).expect("the other").is_empty());
    let hub = &mut tested.players.get_mut(&0).expect("a player").hub;
    hub.measure(&id(1), Duration::from_millis(50));
    tested.game(1).bring(data());
    tested.settle();
    for place in 0..2 {
        let heard = tested.heard(place).expect("the other");
        let trip = heard.iter().find_map(|news| match news {
            GameNews::Starting { trip } => Some(*trip),
            _ => None,
        });
        assert_eq!(trip, Some(Duration::from_millis(25)));
    }
    // It cannot be given twice.
    let game = GameNumber::default().next();
    let again = PeerMessage::Guest(GuestMessage::Bring { game, data: data() });
    let now = tested.now;
    let hub = &mut tested.players.get_mut(&0).expect("a player").hub;
    assert_eq!(hub.hear(id(1), again, now), Err(PeerFault::OutOfPlace));
}

#[test]
fn a_game_that_does_not_start_is_cancelled() {
    let is_cancelled = |tested: &TestedPlayers, place| {
        let game = tested.game(place);
        assert!(matches!(game.poll(), Ok(Some(GameNews::Cancelled))));
        assert!(matches!(game.poll(), Err(OthersLost)));
    };
    let mut tested = TestedPlayers::gathered(3);
    tested.wait(LATER * 60);
    for place in 0..3 {
        is_cancelled(&tested, place);
    }
    assert_eq!(
        tested.members(0),
        [("Kou", Ready), ("Mana", Ready), ("Kakeru", Ready)]
    );
    // Somebody who goes stops it too.
    for leaving in 0..3 {
        let mut tested = TestedPlayers::gathered(3);
        tested.players.get_mut(&leaving).expect("a player").game = None;
        tested.settle();
        for place in (0..3).filter(|place| *place != leaving) {
            is_cancelled(&tested, place);
        }
    }
}

#[test]
fn everybody_hears_what_everybody_plays() {
    let mut tested = playing(4);
    for value in 0..20 {
        for place in 0..4 {
            tested.game(place).play(frame(value * 4 + place as u8));
        }
        tested.wait(TICK);
        tested.wait(TICK);
        for place in 0..4 {
            let heard = tested.heard(place).expect("the others");
            for theirs in (0..4).filter(|theirs| *theirs != place) {
                assert_eq!(played(&heard, theirs), [frame(value * 4 + theirs as u8)]);
            }
        }
    }
}

#[test]
fn what_is_lost_comes_later() {
    let mut tested = playing(3);
    tested.hears_updates = false;
    for value in 0..5 {
        for place in 0..3 {
            tested.game(place).play(frame(value));
        }
        tested.wait(LATER);
    }
    assert!(played(&tested.heard(1).expect("the others"), 0).is_empty());
    tested.hears_updates = true;
    tested.wait(LATER);
    tested.wait(LATER);
    let expected: Vec<_> = (0..5).map(frame).collect();
    for place in 0..3 {
        let heard = tested.heard(place).expect("the others");
        for theirs in (0..3).filter(|theirs| *theirs != place) {
            assert_eq!(played(&heard, theirs), expected, "{theirs} for {place}");
        }
    }
}

#[test]
fn the_others_go_on_without_who_leaves() {
    // The computer of the first player keeps the party, whether they play or not.
    for leaving in 0..3 {
        let mut tested = playing(3);
        for place in 0..3 {
            tested.game(place).play(frame(1));
        }
        tested.wait(TICK);
        tested.wait(TICK);
        tested.players.get_mut(&leaving).expect("a player").game = None;
        tested.settle();
        let others: Vec<_> = (0..3).filter(|place| *place != leaving).collect();
        for place in &others {
            let heard = tested.heard(*place).expect("the others");
            let left = heard.iter().find_map(|news| match news {
                GameNews::Left { place, ticks } => Some((place.index(), *ticks)),
                _ => None,
            });
            assert_eq!(left, Some((leaving, 1)));
        }
        assert_eq!(tested.members(0)[leaving].1, Ready);
        assert_eq!(tested.members(0)[others[0]].1, Playing);
        for place in &others {
            tested.game(*place).play(frame(2));
        }
        tested.wait(TICK);
        tested.wait(TICK);
        for (place, theirs) in [(others[0], others[1]), (others[1], others[0])] {
            let heard = tested.heard(place).expect("the other");
            assert_eq!(played(&heard, theirs), [frame(2)]);
        }
        // Nobody starts another game meanwhile, but the party does afterwards.
        tested.obey(0, PlayerOrder::Start);
        assert_eq!(tested.members(0)[leaving].1, Ready);
        for place in others {
            tested.players.get_mut(&place).expect("a player").game = None;
        }
        tested.settle();
        tested.obey(0, PlayerOrder::Start);
        assert!((0..3).all(|place| tested.player(place).game.is_some()));
    }
}

#[test]
fn everybody_is_alone_without_who_keeps_the_party() {
    let mut tested = playing(3);
    tested.go(0);
    for place in 1..3 {
        assert!(tested.heard(place).is_err());
        assert!(!tested.player(place).hub.is_playing());
    }
    let mut tested = playing(2);
    tested.obey(0, PlayerOrder::LeaveParty);
    assert!(tested.heard(0).is_err() && tested.heard(1).is_err());
}

#[test]
fn a_computer_that_does_not_wait_is_left_out() {
    let mut tested = playing(2);
    let game = GameNumber::default().next();
    let hub = &mut tested.players.get_mut(&0).expect("a player").hub;
    let mut outcome = Ok(());
    for tick in 0..=InputBook::LONGEST_LEAD {
        let update = GuestUpdate {
            game,
            entrances: 0,
            own: InputRun::taken(tick, [frame(1)], PeerUpdate::OWN_ROOM),
            heard: [0; RoomPlace::COUNT],
        };
        outcome = hub.follow(&id(1), PeerUpdate::Guest(update));
    }
    assert!(matches!(outcome, Err(PeerFault::Ahead(_))));
    // What comes late from another game is nothing.
    let late = GuestUpdate {
        own: InputRun::taken(0, [frame(1)], PeerUpdate::OWN_ROOM),
        ..GuestUpdate::default()
    };
    assert_eq!(hub.follow(&id(1), PeerUpdate::Guest(late)), Ok(()));
}

#[test]
fn a_player_who_does_not_wait_goes_on_alone() {
    for ahead in 0..2 {
        let mut tested = playing(2);
        tested.hears_updates = false;
        for _ in 0..=InputBook::LONGEST_LEAD {
            tested.game(ahead).play(frame(1));
        }
        tested.settle();
        assert!(tested.heard(ahead).is_err());
        let heard = tested.heard(1 - ahead).expect("the game");
        assert!(matches!(heard.last(), Some(GameNews::Left { .. })), "{heard:?}");
    }
}

#[test]
fn everybody_compares_their_game_with_the_first_one() {
    let mut tested = playing(3);
    let state = StateDigest { tick: 60, digest: 9 };
    let compares = |tested: &mut TestedPlayers, own: usize, others: &[usize]| {
        tested.game(own).compare(state);
        tested.settle();
        for place in 0..3 {
            let heard = tested.heard(place).expect("the others");
            let known = matches!(&heard[..], [GameNews::Compared { place, state: told }] if place.index() == own && *told == state);
            assert_eq!(known, others.contains(&place), "{heard:?} for {place}");
        }
    };
    compares(&mut tested, 0, &[1, 2]);
    compares(&mut tested, 1, &[0]);
    // Somebody else is the first one afterwards.
    tested.players.get_mut(&0).expect("a player").game = None;
    tested.settle();
    for place in 1..3 {
        tested.heard(place).expect("the others");
    }
    tested.game(1).compare(state);
    tested.settle();
    assert_eq!(tested.heard(2).expect("the others").len(), 1);
}

#[test]
fn a_player_comes_into_the_game_of_the_party() {
    for late in 0..2 {
        let mut tested = playing(3);
        // Whoever keeps the party can come back too.
        let own = if late == 0 { 0 } else { 3 };
        let past = GamePast {
            data: data(),
            tick: 20,
            seats: 4,
            places: RoomPlace::all()
                .take(3)
                .map(|place| (place, PlacePast::default()))
                .collect(),
        };
        assert!(!tested.player(1).party.is_open);
        tested.game(0).keep(past.clone());
        tested.settle();
        assert!(tested.player(1).party.is_open);
        // Whoever comes first afterwards may tell something older, which changes nothing.
        tested.game(1).keep(GamePast {
            tick: 10,
            seats: 0,
            ..past.clone()
        });
        tested.settle();
        assert!(tested.player(1).party.is_open);
        if own == 0 {
            tested.players.get_mut(&0).expect("a player").game = None;
        } else {
            tested.come(3);
            tested.make_friends(3, 1);
            tested.obey(3, PlayerOrder::Join(name("Mana")));
        }
        tested.settle();
        for place in 1..3 {
            tested.heard(place).expect("the others");
        }
        // Once the place of who has left is not needed any more, it can be given again.
        tested.obey(own, PlayerOrder::Enter(true));
        assert_eq!(tested.game(own).place().index(), 3);
        assert_eq!(tested.members(1)[own], (NAMES[own], Playing));
        assert!(tested.heard(own).expect("the others").is_empty());
        tested.game(own).bring(data());
        tested.settle();
        let heard = tested.heard(own).expect("the others");
        assert!(
            heard
                .iter()
                .any(|news| matches!(news, GameNews::Past { past: told, .. } if **told == past)),
            "{heard:?}"
        );
        assert!(matches!(heard.last(), Some(GameNews::PastTold)), "{heard:?}");
        tested.game(own).arrive();
        tested.settle();
        for place in 1..4 {
            let Some(place) = tested.players.contains_key(&place).then_some(place) else {
                continue;
            };
            let heard = tested.heard(place).expect("the others");
            let entered = heard.iter().find_map(|news| match news {
                GameNews::Entered { place, name, tick } => Some((place.index(), name.clone(), *tick)),
                _ => None,
            });
            assert_eq!(entered, Some((3, name(NAMES[own]), 50)), "{heard:?}");
        }
    }
}
