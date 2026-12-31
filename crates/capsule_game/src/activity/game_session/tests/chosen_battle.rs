//! The battle a player chooses in the menu, with its gauges.

use capsule_content::library::ContentLibrary;
use capsule_rehearsal::game::RehearsedGame as _;
use capsule_rehearsal::game::memory::list;

use super::played_session::PlayedSession;
use crate::battle::{BattleSetup, PLAYER_TEAM};
use crate::input::ControlPorts;
use crate::tested_discs::{discs, library};

/// Ticks that are played of each battle.
const PLAYED: u32 = 60;

/// The battles of the menu: with opponents, without any, and played by the machine alone.
fn battles(library: &ContentLibrary) -> [BattleSetup; 3] {
    let usual = BattleSetup::first(library).expect("a battle");
    let mut alone = usual.clone();
    alone.units.retain(|unit| unit.team == PLAYER_TEAM);
    let watched = BattleSetup {
        is_watched: true,
        ..usual.clone()
    };
    [usual, alone, watched]
}

#[test]
fn a_chosen_battle_has_its_gauges() {
    for disc in discs() {
        let count = battles(&library(&disc).expect("the content")).len();
        for number in 0..count {
            let library = library(&disc).expect("the content");
            let battle = battles(&library)[number].clone();
            let mut game = PlayedSession::chosen(library, battle).expect("a battle");
            let mut ports = ControlPorts::default();
            ports.plug(0).expect("a controller");
            for _ in 0..PLAYED {
                game.play(&ports)
                    .unwrap_or_else(|error| panic!("battle {number}: {error:?}"));
            }
            assert!(game.is_chosen(), "battle {number}");
            let gauges = list(game.memory(), &["panel", "elements"]);
            assert!(!gauges.is_empty(), "battle {number}");
        }
    }
}
