//! The machines that shoot once each time the button is pressed go from their upper body to the whole one and back.

use capsule_simulation::input::UnitCommand;
use glam::Vec2;

use crate::attack_start::AttackStart;
use crate::duel::Duel;
use crate::support::{WALK_TILT, libraries};

/// Machines that shoot each time the button is pressed.
const PRESSED: [&str; 4] = ["pl0600", "pl0615", "pl0629", "pl062a"];
/// Machines that shoot several times while it is held.
const HELD: [&str; 2] = ["pl0606", "pl061a"];
/// Shots these fire at most each time.
const HELD_SHOTS: u32 = 5;
/// Far enough for a machine that runs or steps to its target to go on shooting rather than strike.
const DISTANCE: f32 = 2500.0;
/// Ticks from a press to the next one.
const PRESS_PERIOD: u32 = 10;
/// Ticks a machine still runs for once it has begun to shoot, which is over before it can shoot again.
const RUN_TICKS: u32 = 2;
/// Ticks that are enough for all the shots of a test.
const VOLLEY_TICKS: u32 = 160;
/// Ticks a step takes at most.
const LONGEST_STEP: u32 = 90;

/// Whether the upper body shoots alone, and what it plays.
type Shot = (bool, String);

/// What plays a shot of the fighter now, if anything does.
fn shot(duel: &Duel) -> Option<Shot> {
    let state = duel.state(duel.fighter);
    let upper = state.upper.iter().map(|layer| (true, layer));
    let mut layers = upper.chain(std::iter::once((false, &state.body)));
    let (is_upper, layer) = layers.find(|(_, layer)| layer.role.starts_with("shot"))?;
    Some((is_upper, layer.sequence.name.as_ref()?.to_string()))
}

#[test]
fn a_shot_of_the_upper_body_goes_on_with_the_whole_one_once_the_unit_stands() {
    for library in libraries() {
        for borg in PRESSED {
            let mut duel = Duel::new(library, &borg.parse().expect("a valid name"), DISTANCE);
            AttackStart::Running.reach(&mut duel);
            let mut shots = Vec::new();
            for tick in 0..VOLLEY_TICKS {
                duel.run(1, |_| UnitCommand {
                    attack: tick % PRESS_PERIOD == 0,
                    stick: Vec2::Y * if tick < RUN_TICKS { WALK_TILT } else { 0.0 },
                    ..UnitCommand::default()
                });
                shots.extend(shot(&duel));
            }
            shots.dedup();
            assert_eq!(shots[0], (true, "shot_2".to_owned()), "{borg}: {shots:?}");
            assert_eq!(shots[1], (false, "shot_1".to_owned()), "{borg}: {shots:?}");
        }
    }
}

#[test]
fn a_shot_pressed_as_a_step_ends_is_the_one_of_a_unit_that_stands() {
    for library in libraries() {
        for borg in PRESSED.into_iter().chain(HELD) {
            let mut duel = Duel::new(library, &borg.parse().expect("a valid name"), DISTANCE);
            AttackStart::Stepping.reach(&mut duel);
            let ends = (0..LONGEST_STEP).any(|_| {
                duel.run(1, |_| UnitCommand::default());
                duel.state(duel.fighter).body.role == "dash_end"
            });
            assert!(ends, "{borg}");
            duel.run(1, |_| UnitCommand {
                attack: true,
                ..UnitCommand::default()
            });
            assert_eq!(shot(&duel), Some((true, "shot_0".to_owned())), "{borg}");
        }
    }
}

#[test]
fn a_held_button_gives_five_shots() {
    for library in libraries() {
        for borg in HELD {
            let mut duel = Duel::new(library, &borg.parse().expect("a valid name"), DISTANCE);
            let left = |duel: &Duel| duel.state(duel.fighter).ammunition["shot"].count;
            let (mut before, mut spent) = (left(&duel), 0);
            let mut shots = Vec::new();
            for _ in 0..VOLLEY_TICKS {
                duel.run(1, |_| UnitCommand {
                    attack: true,
                    ..UnitCommand::default()
                });
                let now = left(&duel);
                spent += before.saturating_sub(now);
                before = now;
                let shot = shot(&duel);
                if shot.is_none() && !shots.is_empty() {
                    break;
                }
                shots.extend(shot);
            }
            shots.dedup();
            assert_eq!(spent, HELD_SHOTS, "{borg}: {shots:?}");
            assert_eq!(shots[0], (false, "shot_0".to_owned()), "{borg}: {shots:?}");
            assert_eq!(shots[1], (false, "shot_1".to_owned()), "{borg}: {shots:?}");
        }
    }
}
