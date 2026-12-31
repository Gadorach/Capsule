//! The battles that count for a server, from the menus to what they change.

use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use capsule_rehearsal::game::memory::{number, part, word};
use capsule_screen::input::ScreenButton;
use rhai::Dynamic;

use super::computer::{Computer, starts};
use super::pilot::{Action, Hand, Part, chooses, chosen};
use super::tested_meeting::TestedMeeting;
use super::tested_server::TestedServer;
use crate::online::RoomEnd;
use crate::tested_discs::discs;

/// Longest time for anything in the menus, on a computer that does much else.
const PATIENCE: Duration = Duration::from_secs(600);
/// Time between two ticks of the menus, for the others to answer.
const REST: Duration = Duration::from_micros(200);
/// Ticks between two things a player does in the menus.
const PRESS_TICKS: u32 = 4;
/// Seconds a battle lasts at most, and ticks of the longest game that has one.
const BATTLE_SECONDS: u32 = 30;
const LONGEST_GAME: u32 = 12_000;
/// Where the players choose their forces, and where they fight.
const PREPARATION: &str = "online_contest";
const BATTLE: &str = "online_contest_battle";

/// What a player goes through before a battle that counts.
type Way = fn(&Dynamic) -> Option<Action>;

/// Asks for a ranked battle.
fn seeks(memory: &Dynamic) -> Option<Action> {
    match word(memory, &["page"]).as_str() {
        "lobby" | "parties" | "friends" => Some(Action::Presses(ScreenButton::Next)),
        "arena" => chooses(memory, "ranked"),
        _ => None,
    }
}

/// Enters the only tournament there is.
fn enters(memory: &Dynamic) -> Option<Action> {
    match word(memory, &["page"]).as_str() {
        "lobby" | "parties" | "friends" => Some(Action::Presses(ScreenButton::Next)),
        "arena" => chooses(memory, "tournaments"),
        "tournaments" => Some(Action::Presses(ScreenButton::Confirm)),
        "tournament" if chosen(memory) == "step_in" => Some(Action::Presses(ScreenButton::Confirm)),
        _ => None,
    }
}

/// Lets both players go through the menus until something happens to each of them.
fn go_until(computers: &mut [Computer; 2], way: Way, is_done: impl Fn(&mut Computer) -> bool) {
    let start = Instant::now();
    let mut are_done = [false; 2];
    for tick in 0.. {
        for (place, computer) in computers.iter_mut().enumerate() {
            are_done[place] = are_done[place] || is_done(computer);
            if are_done[place] {
                continue;
            }
            let memory = computer.memory();
            let is_free = tick % PRESS_TICKS == 0;
            let action = is_free.then(|| match word(memory, &["page"]).as_str() {
                "door" | "form" => Part::new(place).action(memory),
                _ => way(memory),
            });
            computer.run_own(action.flatten());
        }
        if are_done == [true; 2] {
            return;
        }
        let memories = computers.each_ref().map(Computer::memory);
        assert!(start.elapsed() < PATIENCE, "nothing happens: {memories:#?}");
        thread::sleep(REST);
    }
}

/// Two computers whose players are about to choose their forces for a battle that counts.
fn called(disc: &Path, server: &TestedServer, way: Way) -> [Computer; 2] {
    let mut computers = starts([disc; 2], server.choice()).map(|start| start.turned_on());
    go_until(&mut computers, way, |computer| computer.shared().is_some());
    computers
}

/// Plays the game of both players until a function tells that it is over.
fn play(computers: &mut [Computer; 2], is_over: impl Fn(&str, &Dynamic) -> bool) {
    let mut hands = [Hand::new(3), Hand::new(4)];
    let mut has_fought = false;
    for tick in 0..LONGEST_GAME {
        for (computer, hand) in computers.iter_mut().zip(&mut hands) {
            let side = computer.shared().expect("the game of both");
            let is_fighting = word(side.memory(), &["lead", "state"]) == "playing";
            let state = if is_fighting {
                hand.fights()
            } else if side.screen() == PREPARATION {
                hand.prepares()
            } else {
                hand.chooses()
            };
            side.run(state)
                .unwrap_or_else(|end| panic!("tick {tick}: {end:?}"));
            computer.hear_winner();
        }
        let [first, second] = computers
            .each_mut()
            .map(|computer| computer.shared().expect("the game of both"));
        assert_eq!(
            first.session().digest(),
            second.session().digest(),
            "tick {tick}: {:?} {:?}",
            first.notices(),
            second.notices()
        );
        has_fought |= first.screen() == BATTLE;
        if is_over(&first.screen(), first.memory()) {
            assert!(has_fought || first.screen() == PREPARATION);
            return;
        }
    }
    panic!("the game does not end");
}

fn is_fought(_: &str, memory: &Dynamic) -> bool {
    word(memory, &["lead", "state"]) == "done"
}

/// The verdict that the menus tell a player.
fn verdict(computer: &Computer) -> [String; 2] {
    let verdict = ["known", "server", "verdict"];
    let told = part(computer.memory(), &verdict);
    [word(&told, &["outcome"]), number(&told, &["change"]).to_string()]
}

/// Both players come back to their menus, where the server tells them how the battle ends.
fn judged(computers: &mut [Computer; 2], ends: [Option<RoomEnd>; 2]) -> [[String; 2]; 2] {
    for (computer, end) in computers.iter_mut().zip(ends) {
        computer.leave(end);
    }
    go_until(
        computers,
        |_| None,
        |computer| word(computer.memory(), &["page"]) == "verdict",
    );
    computers.each_ref().map(verdict)
}

fn told(outcome: &str, change: i32) -> [String; 2] {
    [outcome.to_owned(), change.to_string()]
}

#[test]
fn a_ranked_battle_is_played_and_counts() {
    for disc in discs() {
        let meeting = TestedMeeting::new();
        let server = TestedServer::new("ranked", &meeting, BATTLE_SECONDS);
        let mut computers = called(&disc, &server, seeks);
        play(&mut computers, is_fought);
        let [first, second] = judged(&mut computers, [None, None]);
        let is_drawn = [&first, &second].map(|told| told[0] == "drawn") == [true; 2] && first[1] == "0";
        let is_won = [&first[0], &second[0]].contains(&&"won".to_owned())
            && [&first[0], &second[0]].contains(&&"lost".to_owned());
        assert!(is_drawn || is_won, "{first:?} {second:?}");
    }
}

#[test]
fn whoever_leaves_a_battle_that_counts_loses_it() {
    for disc in discs() {
        for leaving in [0, 1] {
            let meeting = TestedMeeting::new();
            let server = TestedServer::new(&format!("left_{leaving}"), &meeting, BATTLE_SECONDS);
            let mut computers = called(&disc, &server, seeks);
            play(&mut computers, |screen, memory| {
                screen == BATTLE && word(memory, &["lead", "state"]) == "playing"
            });
            let mut ends = [Some(RoomEnd::Deserted), Some(RoomEnd::Deserted)];
            ends[leaving] = None;
            let verdicts = judged(&mut computers, ends);
            assert_eq!(verdicts[leaving], told("lost", -16));
            assert_eq!(verdicts[1 - leaving], told("won", 16));
        }
    }
}

#[test]
fn the_players_of_a_tournament_are_called() {
    for disc in discs() {
        let meeting = TestedMeeting::new();
        let server = TestedServer::new("tournament", &meeting, BATTLE_SECONDS);
        let mut computers = called(&disc, &server, enters);
        play(&mut computers, |screen, _| screen == PREPARATION);
        let verdicts = judged(&mut computers, [None, Some(RoomEnd::Deserted)]);
        // A tournament does not change the ranking.
        assert_eq!(verdicts, [told("lost", 0), told("won", 0)]);
        go_until(
            &mut computers,
            |_| None,
            |computer| {
                let has_won = verdict(computer)[0] == "won";
                computer.prizes().len() == usize::from(has_won)
            },
        );
    }
}
