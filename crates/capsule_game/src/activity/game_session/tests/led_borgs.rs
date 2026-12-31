//! The beginning of a battle, for borgs that do not move like the others.

use capsule_simulation::battle::UnitThreads;

use super::played_session::PlayedSession;
use crate::input::ControlPorts;
use crate::tested_discs::{discs, library};

/// A borg that jumps in the air without end, and one that has a number of jumps.
const BORGS: [&str; 2] = ["pl0b00", "pl0200"];
/// Ticks until the battle is there, and those that are played.
const LONGEST_OPENING: u32 = 1_000;
const PLAYED: u32 = 60;

#[test]
fn every_way_to_move_has_its_battle() {
    for disc in discs() {
        let game = library(&disc).and_then(|library| PlayedSession::played(library, UnitThreads::One));
        let mut game = game.unwrap_or_else(|error| panic!("{error:?}"));
        for borg in BORGS {
            let request = format!(
                r#"#{{
                    mission: "mission_146", level: 0, time: 0, mode: "play", name: "",
                    squad: [#{{ number: 1, borg: "{borg}", colour: "normal", level: 0 }}],
                    ally: 0, ally_skill: 0, ally_squad: [],
                }}"#
            );
            game.open_battle(&request).expect("the battle of a mission");
            let mut ports = ControlPorts::default();
            ports.plug(0).expect("a controller");
            let mut play = || {
                game.play(&ports)
                    .unwrap_or_else(|error| panic!("{borg}: {error:?}"));
                game.view()
                    .map(|battle| battle.report().units[0].borg.to_string())
            };
            let led = (0..LONGEST_OPENING).find_map(|_| play());
            assert_eq!(led.as_deref(), Some(borg));
            assert!((0..PLAYED).all(|_| play().is_some()));
        }
    }
}
