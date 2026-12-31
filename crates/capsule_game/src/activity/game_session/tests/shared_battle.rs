//! A battle of the campaign that two players fight together, with the mod that lets them.

use std::collections::BTreeMap;

use capsule_content::library::ContentLibrary;
use capsule_content::modification::ContentChoices;
use capsule_rehearsal::game::RehearsedGame as _;
use capsule_rehearsal::game::memory::number;
use capsule_screen::input::ScreenButton;
use capsule_simulation::battle::UnitThreads;

use super::played_session::PlayedSession;
use crate::battle::PLAYER_TEAM;
use crate::input::ControlPorts;
use crate::tested_discs::{discs, library_with};

/// What lets several players fight together, which is off until a player wants it.
const MOD: &str = "campaign_coop";
/// The borg of the first player, the one that fights first for the second one, and the one that player calls.
const FRAIL: &str = "pl0615";
const STRONG: &str = "pl0b00";
const CALLED: &str = "pl0200";
/// Ticks between two presses of the button that attacks, and of the one that calls another borg.
const ATTACK_TICKS: u32 = 20;
const CALL_TICKS: u32 = 90;
/// Ticks after which a battle has no end.
const LONGEST_BATTLE: u32 = 40_000;
/// Ticks between two presses of the button that goes on, then those until the map is there.
const PRESS_TICKS: u32 = 2;
const LONGEST_RESULTS: u32 = 4_000;
const REQUEST: &str = r#"#{
    mission: "mission_146", level: 0, time: 0, mode: "play", name: "",
    squad: [#{ number: 1, borg: "pl0615", colour: "normal", level: 0 }],
    ally: 1, ally_skill: 0, ally_squad: ["pl0000"],
    port: 0,
    partners: [#{ port: 1, squad: [
        #{ borg: "pl0b00", colour: "normal", level: 9 },
        #{ borg: "pl0200", colour: "normal", level: 0 },
    ] }],
    names: ["", "", "", ""],
}"#;

/// Every borg falls at the first hit, except the first one of the second player.
fn weakened(mut library: ContentLibrary) -> ContentLibrary {
    for (id, borg) in &mut library.borgs {
        let health = if id.as_str() == STRONG { 30_000 } else { 1 };
        borg.health.values_mut().flatten().for_each(|own| *own = health);
    }
    library
}

/// What the players do: the first one nothing, the second one attacks and calls the other borg if it has to.
fn controls(tick: u32, calls: bool) -> ControlPorts {
    let mut ports = ControlPorts::default();
    ports.plug(0).expect("a controller");
    let second = ports.plug(1).expect("a controller");
    second.attack = !calls && tick.is_multiple_of(ATTACK_TICKS);
    second.exchange = calls && tick.is_multiple_of(CALL_TICKS);
    ports
}

#[test]
fn the_second_player_wins_after_the_first_one_has_fallen() {
    for disc in discs() {
        let choices = ContentChoices {
            modifications: BTreeMap::from([(MOD.parse().expect("a valid name"), true)]),
            ..ContentChoices::default()
        };
        let library = library_with(&disc, "mods", choices).map(weakened);
        let game = library.and_then(|library| PlayedSession::played(library, UnitThreads::One));
        let mut game = game.unwrap_or_else(|error| panic!("{error:?}"));
        game.open_battle(REQUEST).expect("the battle of a mission");

        let mut has_called = false;
        let mut has_fallen = false;
        let is_over = (0..LONGEST_BATTLE).any(|tick| {
            game.play(&controls(tick, !has_called))
                .unwrap_or_else(|error| panic!("{error:?}"));
            let Some(battle) = game.view() else {
                return false;
            };
            let report = battle.report();
            let units: Vec<_> = report.seats.iter().map(|seat| &report.units[seat.unit]).collect();
            assert_eq!(units.len(), 2, "each player has a view");
            assert_eq!(units[0].borg.as_str(), FRAIL);
            assert_eq!(units[0].waiting, [], "a player only has the borgs of its force");
            has_called |= units[1].borg.as_str() == CALLED;
            has_fallen |= units[0].is_out && !report.is_over;
            if has_fallen && !report.is_over {
                assert_eq!(report.seats[0].shown, report.seats[1].unit);
            }
            report.is_over
        });
        assert!(is_over && has_called && has_fallen);
        let winner = game.view().and_then(|battle| battle.report().winner);
        assert_eq!(winner, Some(PLAYER_TEAM));

        let is_back = (0..LONGEST_RESULTS).any(|tick| {
            let mut ports = controls(1, false);
            for port in 0..2 {
                let is_pressed = tick.is_multiple_of(PRESS_TICKS);
                let buttons = &mut ports.plug(port).expect("a controller").buttons;
                buttons.extend(is_pressed.then_some(ScreenButton::Confirm));
            }
            game.play(&ports).unwrap_or_else(|error| panic!("{error:?}"));
            game.screen() == "campaign"
        });
        assert!(is_back, "{} is there", game.screen());
        assert_eq!(number(game.memory(), &["campaign", "battles"]), 1);
        assert_eq!(
            number(game.memory(), &["campaign", "missions", "mission_146", "wins"]),
            1
        );
    }
}
