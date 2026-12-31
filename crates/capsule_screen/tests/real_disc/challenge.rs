//! The challenge, from the choice of a course to its battles.

use std::sync::Arc;

use capsule_content::definition::ScreenDefinition;
use capsule_content::definition::battle::BattlePlan;
use capsule_screen::input::ScreenButton;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use rhai::Map;
use rhai::serde::from_dynamic;

use super::local_players::{FILE, LocalPlayers, cost_of};
use super::screen_run::{ScreenRun, libraries, saved_with, script_value, shelves};

const CHALLENGE: &str = "challenge";
/// Ticks each page takes to let the players choose.
const OPENING: usize = 60;
const PAGE: usize = 60;
/// Ticks between the last choice and the next screen.
const LEAVING: usize = 120;
/// Ticks before the end of a course can be read, few borgs being defeated, and those it takes to go away.
const END: usize = 300;
const END_LEAVING: usize = 60;
/// A screen that only opens the next battle of a course.
const ROUND: &str =
    "fn start(screen) { screen.open(\"battle_opening\", challenge_opening(screen, screen.arguments.run)); }

fn update(screen) {}";

fn open(shelf: &SceneShelf, saved: &SavedData, arguments: Map, players: usize) -> LocalPlayers {
    let run = ScreenRun::open(shelf, CHALLENGE, saved, arguments);
    LocalPlayers::open(run, players, OPENING)
}

/// The rules of a course that the disc gives: its energy, then most borgs and the energy of each rival by battle.
fn numbers(shelf: &SceneShelf, table: &str, row: usize, field: &str) -> Vec<i64> {
    let table = &shelf.library().free_tables[&table.parse().expect("a valid name")];
    match &table.rows[row][field] {
        toml::Value::Integer(number) => vec![*number],
        toml::Value::Array(numbers) => numbers.iter().filter_map(toml::Value::as_integer).collect(),
        other => panic!("not numbers: {other}"),
    }
}

/// The players come first, and every machine has borgs that its energy pays for.
/// What can be broken on the stage comes from one of its lists.
fn check_battle(shelf: &SceneShelf, plan: &BattlePlan, players: usize, [course, round]: [usize; 2]) {
    for (side, team) in plan.teams.iter().enumerate() {
        assert_eq!(team.commanders.len(), 2);
        assert_eq!(team.halves_machine, side == 0);
        let (counts, energies) = if side == 0 {
            ("challenge_ally_counts", "challenge_ally_energies")
        } else {
            ("challenge_rival_counts", "challenge_rival_energies")
        };
        for commander in team.commanders.iter().filter(|commander| !commander.is_player) {
            let most = numbers(shelf, counts, course, "values")[round];
            assert!((1..=most).contains(&(commander.squad.len() as i64)));
            let energy = numbers(shelf, energies, course, "values")[round];
            assert!(i64::from(cost_of(shelf, commander)) <= energy);
        }
    }
    let first = plan.teams[0].commanders.iter();
    assert_eq!(first.filter(|commander| commander.is_player).count(), players);
    let lists = shelf.library().stages[&plan.stage].obstacles.len();
    assert!(plan.obstacles.is_some_and(|list| list < lists));
}

#[test]
fn one_player_starts_a_course_with_a_force() {
    for shelf in shelves() {
        let mut challenge = open(shelf, &saved_with("campaign", FILE), Map::new(), 1);
        challenge.press(&[0], ScreenButton::Right, 2);
        challenge.press(&[0], ScreenButton::Confirm, PAGE);
        challenge.press(&[0], ScreenButton::Confirm, PAGE);
        challenge.press(&[0], ScreenButton::Confirm, PAGE);
        challenge.press(&[0], ScreenButton::Confirm, LEAVING);
        let (plan, screen, arguments) = challenge.fight(shelf, "battle_opening");
        assert_eq!(screen, "challenge_battle");
        check_battle(shelf, &plan, 1, [1, 0]);
        let own: Vec<_> = plan.teams[0].commanders[0]
            .squad
            .iter()
            .map(|unit| unit.borg.as_str())
            .collect();
        assert_eq!(own, ["pl0200", "pl0001", "pl0000"]);
        let run: Map = arguments["run"].clone().cast();
        assert_eq!(run["course"].as_int(), Ok(1));
        assert_eq!(run["round"].as_int(), Ok(0));
    }
}

#[test]
fn two_players_bring_forces_that_are_drawn() {
    for shelf in shelves() {
        let mut challenge = open(shelf, &saved_with("campaign", FILE), Map::new(), 2);
        challenge.press(&[0], ScreenButton::Confirm, PAGE);
        challenge.press(&[0], ScreenButton::Right, 2);
        challenge.press(&[0], ScreenButton::Confirm, PAGE);
        for player in 0..2 {
            // The first player does not choose for the second one.
            challenge.press(&[1 - player], ScreenButton::Start, 2);
            challenge.press(&[player], ScreenButton::Start, PAGE);
            challenge.press(&[player], ScreenButton::Left, 2);
            let ticks = if player == 0 { PAGE } else { LEAVING };
            challenge.press(&[player], ScreenButton::Confirm, ticks);
        }
        let (plan, _, _) = challenge.fight(shelf, "battle_opening");
        check_battle(shelf, &plan, 2, [0, 0]);
        let energy = numbers(shelf, "challenge_energies", 0, "energy")[0];
        for (view, commander) in plan.teams[0].commanders.iter().enumerate() {
            assert_eq!((commander.port, commander.view), (Some(view), Some(view)));
            assert!(!commander.squad.is_empty());
            assert!(i64::from(cost_of(shelf, commander)) <= energy);
        }
    }
}

#[test]
fn a_leader_put_away_fights_when_nothing_is_at_hand() {
    let file = r#"#{ name: "A", owned: [], stored: [
        #{ number: 1, borg: "pl0615", colour: "gold", level: 3, experience: 0, is_new: false },
        #{ number: 2, borg: "pl0615", colour: "alternate", level: 5, experience: 0, is_new: false },
        #{ number: 3, borg: "pl0629", colour: "gold", level: 7, experience: 0, is_new: false },
    ], crystals: [], next_number: 4, forces: [], force: 0 }"#;
    for shelf in shelves() {
        let mut challenge = open(shelf, &saved_with("campaign", file), Map::new(), 1);
        for _ in 0..3 {
            challenge.press(&[0], ScreenButton::Confirm, PAGE);
        }
        challenge.press(&[0], ScreenButton::Left, 2);
        challenge.press(&[0], ScreenButton::Confirm, LEAVING);
        let (plan, _, _) = challenge.fight(shelf, "battle_opening");
        let squad = plan.teams[0].commanders[0].squad.iter();
        let squad: Vec<_> = squad
            .map(|unit| (unit.borg.as_str(), unit.colour.as_deref(), unit.level))
            .collect();
        assert_eq!(squad, [("pl0615", Some("alternate"), Some(5))]);
    }
}

#[test]
fn a_player_changes_the_forces_in_the_garage() {
    for shelf in shelves() {
        let mut challenge = open(shelf, &saved_with("campaign", FILE), Map::new(), 1);
        for _ in 0..3 {
            challenge.press(&[0], ScreenButton::Confirm, PAGE);
        }
        challenge.press(&[0], ScreenButton::Extra, PAGE);
        let (screen, arguments) = challenge.next_screen();
        assert_eq!(screen, "garage");
        assert_eq!(arguments["limit"].as_int(), Ok(1500));
        let back: Map = arguments["back"].clone().cast();
        let mut given: Map = back["arguments"].clone().cast();
        given.insert("stock".into(), arguments["stock"].clone());

        let mut challenge = open(shelf, &saved_with("campaign", FILE), given, 1);
        challenge.press(&[0], ScreenButton::Confirm, LEAVING);
        let (plan, _, _) = challenge.fight(shelf, "battle_opening");
        check_battle(shelf, &plan, 1, [0, 0]);
    }
}

#[test]
fn nobody_is_asked_before_a_file_is_loaded() {
    for shelf in shelves() {
        let mut challenge = open(shelf, &saved_with("campaign", FILE), Map::new(), 1);
        challenge.press(&[0], ScreenButton::Cancel, PAGE);
        assert_eq!(challenge.next_screen().0, "title");

        let mut challenge = open(shelf, &saved_with("campaign", FILE), Map::new(), 1);
        challenge.press(&[0], ScreenButton::Confirm, PAGE);
        challenge.press(&[0], ScreenButton::Confirm, PAGE);
        challenge.press(&[0], ScreenButton::Cancel, PAGE);
        assert!(challenge.run.request.is_none());
        challenge.press(&[0], ScreenButton::Left, 2);
        challenge.press(&[0], ScreenButton::Confirm, PAGE);
        assert_eq!(challenge.next_screen().0, "title");
    }
}

/// A course that is played by some players, whose names are known.
fn course_run(course: usize, players: usize, rest: &str) -> Map {
    let players: Vec<_> = (0..players)
        .map(|port| {
            format!(
                "#{{ port: {port}, name: \"A\", points: 1500, squad: [#{{ borg: \"pl0000\", colour: \"normal\", level: 0 }}],
                    defeated: [\"pl0000\", \"pl0001\", \"pl0200\", \"pl0000\", \"pl0001\", \"pl0200\", \"pl0000\", \"pl0001\"] }}"
            )
        })
        .collect();
    script_value(&format!(
        "#{{ course: {course}, stage: (), ticks: 9000, players: [{}], {rest} }}",
        players.join(", ")
    ))
    .cast()
}

#[test]
fn every_battle_of_a_course_has_its_machines_and_another_stage() {
    for mut library in libraries() {
        let challenge = &library.screens[&CHALLENGE.parse().expect("a valid name")];
        let round = ScreenDefinition {
            script: ROUND.to_owned(),
            uses: [
                "challenge_rounds",
                "brought_files",
                "battle_names",
                "battle_starts",
            ]
            .map(|script| script.parse().expect("a valid name"))
            .to_vec(),
            ..challenge.clone()
        };
        library
            .screens
            .insert("round".parse().expect("a valid name"), round);
        let shelf = SceneShelf::new(Arc::new(library));
        for course in 0..3 {
            let mut run = course_run(course, 1, "round: 0");
            let mut last = String::new();
            for round in 0..numbers(&shelf, "challenge_rounds", course, "rounds")[0] {
                run.insert("round".into(), round.into());
                let arguments = Map::from([("run".into(), run.clone().into())]);
                let screen = ScreenRun::open(&shelf, "round", &SavedData::default(), arguments);
                let mut players = LocalPlayers::open(screen, 1, 1);
                let (_, arguments) = players.next_screen();
                let plan = from_dynamic(&arguments["plan"]).expect("a battle");
                check_battle(&shelf, &plan, 1, [course, round as usize]);
                let next: Map = arguments["arguments"].clone().cast();
                run = next["run"].clone().cast();
                let stage = run["stage"].to_string();
                assert_ne!(stage, last);
                last = stage;
            }
        }
    }
}

#[test]
fn a_course_ends_when_every_player_has_read_what_was_done() {
    for shelf in shelves() {
        for (players, is_won) in [(1, true), (2, true), (2, false)] {
            let run = course_run(2, players, "round: 15");
            let arguments = Map::from([("run".into(), run.into()), ("is_won".into(), is_won.into())]);
            let end = ScreenRun::open(shelf, "challenge_end", &SavedData::default(), arguments);
            let mut end = LocalPlayers::open(end, players, END);
            for player in 0..players {
                assert!(end.run.request.is_none());
                end.press(&[player], ScreenButton::Down, 2);
                end.press(&[player], ScreenButton::Confirm, END_LEAVING);
            }
            assert_eq!(end.next_screen().0, "opening");
        }
    }
}
