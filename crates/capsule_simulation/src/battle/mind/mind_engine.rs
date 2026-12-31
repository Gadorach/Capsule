use capsule_script::engine::portable_engine;
use glam::Vec2;
use rhai::{Engine, FLOAT};

use super::luck::Luck;
use super::place_functions;
use super::seen_shot::SeenShot;
use super::seen_thing::SeenThing;
use super::seen_unit::SeenUnit;
use super::world::World;
use crate::angle::Heading;
use crate::input::{COMMAND_FIELDS, UnitCommand};
use crate::script::{register_fields, register_game_functions};

/// Compiles and runs the scripts of the minds.
#[derive(Debug)]
pub(in crate::battle) struct MindEngine {
    pub(super) engine: Engine,
}

impl MindEngine {
    /// An engine with everything a mind can see and do.
    pub(in crate::battle) fn new() -> Self {
        let mut engine = portable_engine();
        register_game_functions(&mut engine);
        place_functions::register(&mut engine);
        Luck::register(&mut engine);
        SeenUnit::register(&mut engine);
        SeenShot::register(&mut engine);
        SeenThing::register(&mut engine);
        World::register(&mut engine);
        engine
            .register_type_with_name::<UnitCommand>("Command")
            .register_fn("steer", steer);
        register_fields::<UnitCommand, UnitCommand>(&mut engine, COMMAND_FIELDS);
        Self { engine }
    }
}

/// Tilts the stick to a direction of the stage, whatever the unit sees.
fn steer(command: &mut UnitCommand, heading: FLOAT, tilt: FLOAT) {
    let way = Heading::from_degrees(heading - command.view.degrees()).vector();
    // The right of someone who looks along Z is the opposite of X.
    command.stick = Vec2::new(-way.x, way.z) * tilt;
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::StickPushDefinition;

    use super::*;
    use crate::input::{ControlRules, InputTracker};

    #[test]
    fn the_stick_leads_where_the_mind_wants() {
        let rules = ControlRules {
            dead_zone: 0.3,
            directions: 8,
            push: StickPushDefinition {
                from: 0.2,
                to: 0.7,
                ahead_ticks: 2,
                side_ticks: 3,
                wait_ticks: 5,
            },
            jump_wait_ticks: 5,
        };
        for heading in [0.0, 45.0, 90.0, 180.0, -135.0] {
            for view in [0.0, 90.0, -45.0] {
                let mut command = UnitCommand {
                    view: Heading::from_degrees(view),
                    ..UnitCommand::default()
                };
                steer(&mut command, heading, 0.8);
                let input = InputTracker::default().advance(&command, &rules);
                assert!(input.moves);
                assert_eq!(input.heading.degrees(), heading);
            }
        }
    }
}
