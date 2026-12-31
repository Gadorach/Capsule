//! What the player sees of a borg that is defeated.

use capsule_content::definition::common::DefinitionId;
use capsule_simulation::battle::UnitThreads;

use super::played_session::PlayedSession;
use crate::input::ControlPorts;
use crate::tested_discs::{discs, library};

/// The borg that is defeated, and the one that comes after it.
const BORG: &str = "pl0b00";
const NEXT_BORG: &str = "pl0200";
/// Ticks until the first borg is defeated, and until the next one is there.
const LONGEST_BATTLE: u32 = 6_000;
const LONGEST_ABSENCE: u32 = 600;
/// Share of the nearest distance of the camera it can lose while it goes up or down.
const SLACK: f32 = 0.8;

#[test]
fn the_camera_stays_behind_a_defeated_borg() {
    for disc in discs() {
        let mut library = library(&disc).expect("the disc is supported");
        let id: DefinitionId = BORG.parse().expect("a valid name");
        let borg = library.borgs.get_mut(&id).expect("a borg of the disc");
        // The first hit is enough.
        for health in borg.health.values_mut() {
            health.fill(1);
        }
        let nearest = borg.camera.minimum_distance * SLACK;
        let game = PlayedSession::played(library, UnitThreads::One);
        let mut game = game.unwrap_or_else(|error| panic!("{error:?}"));
        let request = format!(
            r#"#{{
                mission: "mission_146", level: 0, time: 0, mode: "play", name: "",
                squad: [
                    #{{ number: 1, borg: "{BORG}", colour: "normal", level: 0 }},
                    #{{ number: 2, borg: "{NEXT_BORG}", colour: "normal", level: 0 }},
                ],
                ally: 0, ally_skill: 0, ally_squad: [],
            }}"#
        );
        game.open_battle(&request).expect("the battle of a mission");
        let mut ports = ControlPorts::default();
        ports.plug(0).expect("a controller");
        let mut play = || {
            game.play(&ports).unwrap_or_else(|error| panic!("{error:?}"));
            let battle = game.view()?;
            Some((battle.report(), battle.camera(0, 1.0)?))
        };
        let is_defeated =
            (0..LONGEST_BATTLE).any(|_| play().is_some_and(|(report, _)| report.units[0].is_defeated));
        assert!(is_defeated, "nothing has defeated the borg");
        let mut seen = 0;
        for _ in 0..LONGEST_ABSENCE {
            let (report, camera) = play().expect("the battle goes on");
            let unit = &report.units[0];
            if !unit.is_defeated {
                break;
            }
            if !unit.is_there {
                continue;
            }
            seen += 1;
            let [x, _, z] = unit.position;
            let distance = camera.eye.distance(camera.focus);
            let gap = (camera.focus.x - x).hypot(camera.focus.z - z);
            assert_eq!(report.seats[0].shown, 0);
            assert!(!report.seats[0].is_watching);
            assert!(
                distance >= nearest && gap < 1.0,
                "{distance} {gap} after {seen} ticks"
            );
        }
        assert!(seen > 30, "the borg has gone after {seen} ticks");
        let next = play().expect("the battle goes on").0.units[0].borg.to_string();
        assert_eq!(next, NEXT_BORG);
    }
}
