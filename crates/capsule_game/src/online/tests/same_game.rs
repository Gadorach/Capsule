use std::collections::BTreeSet;
use std::path::Path;

use capsule_rehearsal::game::memory::{list, number, word};
use capsule_screen::input::ScreenButton;

use super::computer::{ComputerStart, SharedSide, VERSUS, starts};
use super::pilot::{Hand, NAMES, meet};
use super::tested_meeting::TestedMeeting;
use crate::input::ControlState;
use crate::tested_discs::discs;

/// The screen where the players of a versus choose their forces.
pub const FORCES: &str = "online_forces";
/// The screen where the campaign is played, which tells the name of its player.
const CAMPAIGN: &str = "campaign";
/// The screens where the first player of the party chooses a mode, and where everybody joins it.
const MODES: &str = "mode_choice";
const MODE_PLAYERS: &str = "mode_players";
/// One of the modes.
const TOURNAMENT: &str = "mode_tournament";
/// Ticks between two presses in these screens, for each one to be seen before the next one whatever the delay is.
const CHOICE_TICKS: u32 = 40;
/// Lines shown of what differs.
const SHOWN_LINES: usize = 20;

/// What the players go through in each game.
const VERSUS_TRIP: Trip = Trip {
    game: VERSUS,
    mode: None,
    ticks: 12_000,
    screens: &[FORCES, "battle_opening", "online_battle"],
};
const CHALLENGE_TRIP: Trip = Trip {
    game: "challenge",
    mode: None,
    ticks: 9_000,
    screens: &["challenge", "battle_opening", "challenge_battle"],
};
const CAMPAIGN_TRIP: Trip = Trip {
    game: "story",
    mode: None,
    ticks: 20_000,
    screens: &["story", "campaign", "campaign_battle"],
};
const TOURNAMENT_TRIP: Trip = Trip {
    game: "challenge",
    mode: Some(TOURNAMENT),
    ticks: 9_000,
    screens: &["mode_players", "mode_join", "mode_tournament", "mode_match"],
};

/// What the players go through.
struct Trip<'a> {
    /// The game that the first player has chosen.
    game: &'a str,
    /// The mode that they choose where the modes are listed, or nothing for the first one.
    mode: Option<&'static str>,
    /// Ticks they play.
    ticks: u32,
    /// Screens they have to see.
    screens: &'a [&'a str],
}

/// What a player does, the first one choosing the mode when there are several.
pub fn plays(side: &SharedSide, place: usize, hand: &mut Hand, tick: u32) -> ControlState {
    if let Some(button) = goes_to_mode(side, place, hand.mode()) {
        let mut state = ControlState::default();
        let is_pressed = tick.is_multiple_of(CHOICE_TICKS);
        state.buttons.extend(button.filter(|_| is_pressed));
        return state;
    }
    if side.screen() == FORCES {
        hand.prepares()
    } else if word(side.memory(), &["lead", "state"]) == "playing" {
        hand.fights()
    } else {
        hand.chooses()
    }
}

/// The button a player presses in the screens that lead to a mode, if one of them is there.
fn goes_to_mode(side: &SharedSide, place: usize, wanted: Option<&str>) -> Option<Option<ScreenButton>> {
    let memory = side.memory();
    match side.screen().as_str() {
        MODES => {
            let modes = list(memory, &["modes"]);
            let chosen = modes.get(number(memory, &["list", "chosen"]) as usize);
            let is_chosen =
                chosen.is_some_and(|mode| wanted.is_none_or(|wanted| word(mode, &["mode"]) == wanted));
            let button = if is_chosen {
                ScreenButton::Confirm
            } else {
                ScreenButton::Down
            };
            Some((place == 0).then_some(button))
        }
        MODE_PLAYERS => {
            let has_joined = list(memory, &["ports"]).len() > 1;
            Some(((place == 0) == has_joined).then_some(ScreenButton::Confirm))
        }
        _ => None,
    }
}

/// What is not the same in the battles, then in the voices and in what the scripts of the two screens hold.
fn differences(sides: [&SharedSide; 2]) -> String {
    let battles = sides.map(|side| {
        side.session()
            .battle()
            .map(|view| format!("{:#?}", view.battle()))
            .unwrap_or_default()
    });
    let voices = sides.map(|side| format!("{:#?}", side.voices()));
    let memories = sides.map(|side| format!("{:#?}", side.memory()));
    [battles, voices, memories].iter().map(first_difference).collect()
}

/// The first lines that are not the same, after what they are in.
fn first_difference([first, second]: &[String; 2]) -> String {
    let lines: Vec<_> = first.lines().zip(second.lines()).collect();
    let Some(place) = lines.iter().position(|(one, other)| one != other) else {
        return String::new();
    };
    let depth = |line: &str| line.len() - line.trim_start().len();
    let mut around = Vec::new();
    let mut inner = depth(lines[place].0);
    for (line, _) in lines[..place].iter().rev() {
        if depth(line) < inner {
            inner = depth(line);
            around.push(line.trim());
        }
    }
    let around: Vec<_> = around.into_iter().rev().collect();
    let shown = lines[place..].iter().take(SHOWN_LINES);
    let shown: Vec<_> = shown
        .map(|(one, other)| format!("{} <> {}", one.trim(), other.trim()))
        .collect();
    format!("{}\n{}\n", around.join(" "), shown.join("\n"))
}

/// The names of the players of a versus that are not those of their accounts.
fn written_names(side: &SharedSide) -> BTreeSet<String> {
    let memory = side.memory();
    let choices = list(memory, &["choices"]);
    let names = choices.iter().map(|choice| word(choice, &["name"]));
    let others = names.zip(NAMES).enumerate().filter(|(place, (name, own))| {
        name != own && word(memory, &["players", &place.to_string(), "kind"]) == "joined"
    });
    others.map(|(_, (name, _))| name).collect()
}

/// Plays the same game on two computers with their discs, and looks at both after each tick.
fn travel(discs: [&Path; 2], trip: &Trip) {
    let meeting = TestedMeeting::new();
    let starts = starts(discs, meeting.choice());
    let mut computers = starts.map(|start| {
        ComputerStart {
            game: trip.game,
            ..start
        }
        .turned_on()
    });
    meet(&mut computers);
    let mut hands = [3, 4].map(|seed| Hand::new(seed).choosing(trip.mode));
    let mut screens = BTreeSet::new();
    for tick in 0..trip.ticks {
        let sides = computers
            .each_mut()
            .map(|computer| computer.shared().expect("the shared game"));
        for (place, (side, hand)) in sides.into_iter().zip(&mut hands).enumerate() {
            let state = plays(side, place, hand, tick);
            if let Err(end) = side.run(state) {
                panic!("tick {tick} on {}: {end:?}", side.screen());
            }
            assert!(side.notices().is_empty(), "tick {tick}: {:?}", side.notices());
        }
        let [first, second] = computers
            .each_mut()
            .map(|computer| &*computer.shared().expect("the shared game"));
        let screen = first.screen();
        assert!(
            screen == second.screen() && first.session().digest() == second.session().digest(),
            "tick {tick} on {screen} and {}\n{}",
            second.screen(),
            differences([first, second])
        );
        if screen == CAMPAIGN {
            assert_eq!(word(first.memory(), &["scene", "player_name"]), NAMES[0]);
        }
        if screen == FORCES {
            assert_eq!(written_names(first), BTreeSet::new(), "tick {tick}");
        }
        screens.insert(screen);
    }
    for screen in trip.screens {
        assert!(screens.contains(*screen), "{screen} among {screens:?}");
    }
}

/// Plays with the same disc on both computers.
fn travel_with_one_disc(trip: &Trip) {
    for disc in discs() {
        travel([&disc; 2], trip);
    }
}

/// Plays with each disc of the tests on the first computer, and with another one on the second one.
fn travel_with_two_discs(trip: &Trip) {
    let discs = discs();
    for first in &discs {
        for second in discs.iter().filter(|second| *second != first) {
            travel([first, second], trip);
        }
    }
}

#[test]
fn two_computers_play_the_same_versus() {
    travel_with_one_disc(&VERSUS_TRIP);
}

#[test]
fn two_computers_play_the_same_challenge() {
    travel_with_one_disc(&CHALLENGE_TRIP);
}

#[test]
fn two_computers_play_the_same_campaign() {
    travel_with_one_disc(&CAMPAIGN_TRIP);
}

#[test]
fn two_computers_play_the_same_tournament() {
    travel_with_one_disc(&TOURNAMENT_TRIP);
}

#[test]
fn two_editions_play_the_same_versus() {
    travel_with_two_discs(&VERSUS_TRIP);
}

#[test]
fn two_editions_play_the_same_challenge() {
    travel_with_two_discs(&CHALLENGE_TRIP);
}

#[test]
fn two_editions_play_the_same_campaign() {
    travel_with_two_discs(&CAMPAIGN_TRIP);
}

#[test]
fn two_editions_play_the_same_tournament() {
    travel_with_two_discs(&TOURNAMENT_TRIP);
}
