//! The battles of the campaign that several players fight together, with the mod that lets them.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use capsule_content::definition::battle::{BattlePlan, CommanderPlan};
use capsule_content::definition::common::DefinitionId;
use capsule_content::modification::ContentChoices;
use capsule_screen::input::ScreenButton;
use capsule_screen::player::ScreenOpening;
use capsule_screen::saved::SavedData;
use capsule_screen::shelf::SceneShelf;
use rhai::{INT, Map};

use super::local_players::{FILE, LocalPlayers, battle_after, resting};
use super::screen_run::{ScreenRun, saved_with, script_value, shelves, shelves_with};

/// What lets several players fight together, which is off until a player wants it.
const MOD: &str = "campaign_coop";
const PLAYERS: &str = "coop_players";
const OPENING: &str = "campaign_versus";
/// Ticks until the players can choose, those a choice takes, and those before the battle.
const READY: usize = 60;
const CHOICE: usize = 40;
const LEAVING: usize = 90;
/// The controller of the player who leads the campaign.
const LEADER: usize = 1;
/// The first ally of the campaign, and nobody.
const ALLY: INT = 1;
const NOBODY: INT = 0;
/// Which of its squads the second character of the campaign leads at the moment of the battles.
const MOMENT: usize = 3;
/// How many forces come after the last character: the one of the campaign, then the one that is drawn at random.
const FORCES: usize = 2;

static SHELVES: LazyLock<Vec<SceneShelf>> = LazyLock::new(|| {
    shelves_with(
        "mods",
        &ContentChoices {
            modifications: BTreeMap::from([(MOD.parse().expect("a valid name"), true)]),
            ..ContentChoices::default()
        },
    )
});

/// A campaign with one force, which some characters have joined.
fn campaign(joined: &str) -> SavedData {
    let known = format!(
        r#"{} + #{{
            replay: (), clears: 0, companions: [], joined: [{joined}], squads: #{{ commander_02: {MOMENT} }},
        }}"#,
        FILE
    );
    saved_with("campaign", &known)
}

/// What the map of the campaign knows of a battle that the player of a controller has accepted.
fn request(ally: INT, port: usize) -> Map {
    let request = script_value(&format!(
        r#"#{{
            mission: "mission_146", level: 0, time: 0, mode: "replay", name: "KOU",
            squad: [#{{ number: 3, borg: "pl0200", colour: "normal", level: 0 }}],
            ally: {ally}, ally_skill: 4, ally_squad: if {ally} == 0 {{ [] }} else {{ ["pl0001"] }},
            port: {port}, energy: 1500, back: #{{ mode: "back", mission: "mission_146" }},
        }}"#
    ));
    request.cast()
}

fn open(shelf: &SceneShelf, saved: &SavedData, ally: INT, players: usize) -> LocalPlayers {
    let screen = PLAYERS.parse().expect("a valid name");
    let run = ScreenRun::begin(
        shelf,
        ScreenOpening {
            arguments: request(ally, LEADER),
            held: resting(players),
            saved: saved.clone().into(),
            ..ScreenOpening::new(screen, 1)
        },
    );
    LocalPlayers::open(run, players, READY)
}

/// The battle of a player alone, as it is without the mod.
fn usual_battle(shelf: &SceneShelf) -> BattlePlan {
    let saved = campaign("");
    battle_after(ScreenRun::open(shelf, OPENING, &saved, request(ALLY, 0))).0
}

fn squad(commander: &CommanderPlan) -> Vec<&str> {
    commander.squad.iter().map(|unit| unit.borg.as_str()).collect()
}

/// The controller and the view of a player.
fn seat(commander: &CommanderPlan) -> (bool, Option<usize>, Option<usize>) {
    (commander.is_player, commander.port, commander.view)
}

#[test]
fn a_player_alone_goes_straight_to_the_usual_battle() {
    let usual = shelves().iter().map(usual_battle);
    for (shelf, usual) in SHELVES.iter().zip(usual) {
        for screen in ["campaign", "force_choice"] {
            let screen = &shelf.library().screens[&screen.parse().expect("a valid name")];
            assert_eq!(screen.values["battle"].as_str(), Some(PLAYERS));
        }
        let run = ScreenRun::open(shelf, PLAYERS, &campaign(""), request(ALLY, 0));
        let (plan, _, _) = LocalPlayers::open(run, 1, 1).fight(shelf, OPENING);
        assert_eq!(plan, usual);
        assert_eq!(seat(&plan.teams[0].commanders[0]), (true, None, None));
        assert_eq!(seat(&plan.teams[0].commanders[1]), (false, None, None));
    }
}

#[test]
fn a_partner_leads_in_the_place_of_the_ally() {
    for shelf in SHELVES.iter() {
        let usual = usual_battle(shelf);
        let ally = &usual.teams[0].commanders[1].commander;
        // The ally comes first, then the force of the campaign, whose player is nobody else.
        for (moves, borgs, commander) in [
            (0, &["pl0001"][..], ally),
            (1, &["pl0200", "pl0001", "pl0000"], &None),
        ] {
            let mut players = open(shelf, &campaign(""), ALLY, 2);
            players.press(&[0], ScreenButton::Confirm, CHOICE);
            for _ in 0..moves {
                players.press(&[0], ScreenButton::Right, 1);
            }
            players.press(&[0], ScreenButton::Confirm, CHOICE);
            players.press(&[LEADER], ScreenButton::Confirm, CHOICE + LEAVING);
            let (plan, screen, arguments) = players.fight(shelf, OPENING);
            assert_eq!(screen, "campaign_battle");
            assert_eq!(arguments["mission"].to_string(), "mission_146");
            let ours = &plan.teams[0].commanders;
            assert_eq!(ours.len(), 2);
            assert_eq!(seat(&ours[0]), (true, Some(LEADER), Some(0)));
            assert_eq!(squad(&ours[0]), ["pl0200"]);
            assert_eq!(seat(&ours[1]), (true, Some(0), Some(1)));
            assert_eq!(squad(&ours[1]), borgs);
            assert_eq!(&ours[1].commander, commander);
            assert_eq!(plan.teams[1], usual.teams[1]);

            // The next battle finds the player again.
            let mut players = open(shelf, &players.run.saved, ALLY, 2);
            players.press(&[0, LEADER], ScreenButton::Confirm, CHOICE + LEAVING);
            let (plan, _, _) = players.fight(shelf, OPENING);
            assert_eq!(squad(&plan.teams[0].commanders[1]), borgs);
        }
    }
}

#[test]
fn the_partners_come_beside_when_there_is_no_ally() {
    for shelf in SHELVES.iter() {
        let mut players = open(shelf, &campaign(""), NOBODY, 4);
        // The last one leaves again.
        players.press(&[0, 2, 3], ScreenButton::Start, CHOICE);
        players.press(&[3], ScreenButton::Cancel, CHOICE);
        // Only one of them can be the character who is there, and the other has the force of the campaign.
        players.press(&[0, LEADER, 2], ScreenButton::Start, CHOICE + LEAVING);
        let (plan, _, _) = players.fight(shelf, OPENING);
        let ours = &plan.teams[0].commanders;
        let seats: Vec<_> = ours.iter().map(seat).collect();
        assert_eq!(
            seats,
            [
                (true, Some(LEADER), Some(0)),
                (true, Some(0), Some(1)),
                (true, Some(2), Some(2)),
            ]
        );
        assert_eq!(squad(&ours[2]), ["pl0200", "pl0001", "pl0000"]);
    }
}

#[test]
fn each_player_is_another_character_of_the_story() {
    let characters = ["commander_01", "commander_02"];
    let saved = campaign(r#""commander_01", "commander_02""#);
    for shelf in SHELVES.iter() {
        // Whoever goes round finds every character but the one of the other player.
        for moves in [0, FORCES + 1] {
            let mut players = open(shelf, &saved, ALLY, 3);
            players.press(&[0], ScreenButton::Confirm, CHOICE);
            players.press(&[2], ScreenButton::Confirm, CHOICE);
            for _ in 0..moves {
                players.press(&[2], ScreenButton::Right, 1);
            }
            players.press(&[0, 2], ScreenButton::Confirm, CHOICE);
            players.press(&[LEADER], ScreenButton::Confirm, CHOICE + LEAVING);
            let (plan, _, _) = players.fight(shelf, OPENING);
            let ours = &plan.teams[0].commanders;
            let known: Vec<_> = ours[1..]
                .iter()
                .map(|player| player.commander.as_ref().map(DefinitionId::as_str))
                .collect();
            assert_eq!(known, characters.map(Some));
            assert_eq!(squad(&ours[1]), ["pl0001"]);
            let second = &shelf.library().commanders[&characters[1].parse().expect("a valid name")];
            let borgs: Vec<_> = second.squads[MOMENT].iter().map(|borg| borg.as_str()).collect();
            assert_eq!(squad(&ours[2]), borgs);
        }
    }
}

#[test]
fn the_players_go_back_to_the_map_with_the_first_one() {
    for shelf in SHELVES.iter() {
        let mut players = open(shelf, &campaign(""), ALLY, 2);
        players.press(&[LEADER], ScreenButton::Cancel, LEAVING);
        let (screen, arguments) = players.next_screen();
        assert_eq!(screen, "campaign");
        assert_eq!(arguments["mode"].to_string(), "back");
    }
}
