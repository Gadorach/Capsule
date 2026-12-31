//! Players who do not know each other, and to whom the server gives a battle.

use std::time::Duration;

use super::tested_players::{LATER, NAMES, TestedPlayers, id, name, occupation};
use crate::hub::PlayerOrder;
use crate::message::{Refusal, SharedData};
use crate::party::MemberState::{Playing, Ready};
use crate::service::{Contest, ContestKind, ContestNumber, ContestPlayer, ContestRules, PlayerRequest};

const NUMBER: ContestNumber = ContestNumber(7);
/// Seconds the players have to meet.
const PATIENCE: u32 = 60;

pub fn meet(opponent: usize, is_host: bool) -> PlayerOrder {
    PlayerOrder::Meet(Box::new(Contest {
        number: NUMBER,
        kind: ContestKind::Ranked,
        rules: ContestRules {
            energy: 2000,
            seconds: 600,
            level: 4,
        },
        opponent: ContestPlayer {
            name: name(NAMES[opponent]),
            key: id(opponent),
            points: 1000,
        },
        is_host,
        patience: PATIENCE,
    }))
}

/// Players who are no friends and wait where the games start.
fn strangers(count: usize) -> TestedPlayers {
    let mut tested = TestedPlayers::new();
    for place in 0..count {
        tested.come(place);
        tested.obey(place, PlayerOrder::Occupy(occupation(true)));
    }
    tested
}

fn requests(tested: &mut TestedPlayers, place: usize) -> Vec<PlayerRequest> {
    let player = tested.players.get_mut(&place).expect("a player who is online");
    let mut requests = player.hub.take_requests();
    requests.retain(|request| !matches!(request, PlayerRequest::Lend(_)));
    requests
}

#[test]
fn two_strangers_play_once_both_are_there() {
    let mut tested = strangers(3);
    tested.obey(1, meet(0, false));
    assert!(tested.player(1).game.is_none());
    assert_eq!(requests(&mut tested, 1), [PlayerRequest::Come(NUMBER)]);
    tested.obey(0, meet(1, true));
    tested.wait(LATER);
    assert_eq!(tested.members(0), [("Kou", Playing), ("Mana", Playing)]);
    assert!(tested.player(0).game.is_some() && tested.player(1).game.is_some());
    assert_eq!(requests(&mut tested, 0)[0], PlayerRequest::Come(NUMBER));
}

#[test]
fn nobody_else_comes_into_a_duel() {
    let mut tested = TestedPlayers::of_friends(3);
    for place in 0..3 {
        tested.obey(place, PlayerOrder::Occupy(occupation(true)));
    }
    tested.obey(0, meet(1, true));
    tested.obey(2, PlayerOrder::Join(name("Kou")));
    assert_eq!(tested.refusal(2), Some(Refusal::FullParty));
    tested.obey(0, PlayerOrder::Invite(name("Kakeru")));
    assert_eq!(tested.refusal(0), Some(Refusal::FullParty));
}

#[test]
fn the_players_of_a_duel_part_once_the_server_has_judged_it() {
    let mut tested = strangers(2);
    tested.obey(0, meet(1, true));
    tested.obey(1, meet(0, false));
    tested.wait(LATER);
    for place in 0..2 {
        tested.game(place).bring(SharedData::pack(&[1]).expect("a byte"));
    }
    tested.wait(LATER);
    assert_eq!(
        requests(&mut tested, 1),
        [PlayerRequest::Come(NUMBER), PlayerRequest::Start(NUMBER)]
    );
    for place in 0..2 {
        tested.players.get_mut(&place).expect("a player").game = None;
    }
    tested.wait(LATER);
    // The server has not told anything yet.
    assert_eq!(tested.members(0), [("Kou", Ready), ("Mana", Ready)]);
    assert!(tested.player(0).game.is_none());
    for place in 0..2 {
        tested
            .players
            .get_mut(&place)
            .expect("a player")
            .hub
            .end_duel(NUMBER);
    }
    tested.wait(LATER);
    assert_eq!(tested.members(0), [("Kou", Ready)]);
    assert_eq!(tested.members(1), [("Mana", Ready)]);
}

#[test]
fn a_player_who_waits_for_nobody_is_free_again() {
    let mut tested = strangers(1);
    tested.obey(0, meet(1, false));
    tested.wait(Duration::from_secs(PATIENCE.into()) + LATER);
    assert_eq!(tested.members(0), [("Kou", Ready)]);
    assert_eq!(tested.refusal(0), None);
}
