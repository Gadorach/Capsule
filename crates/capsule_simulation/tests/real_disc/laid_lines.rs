//! The worms let out a line, which strikes what crosses it once they have let it go.

use capsule_simulation::angle::Heading;
use capsule_simulation::input::UnitCommand;
use glam::{Vec2, Vec3};

use crate::duel::Duel;
use crate::support::{battle, libraries, spawn};

const WORMS: [&str; 2] = ["pl0501", "pl050d"];
/// A borg that runs fast enough to cross the line before it goes out.
const RUNNER: &str = "pl0000";
/// Distance of the borg that crosses the line.
const DISTANCE: f32 = 500.0;
/// Time the worm runs before it lets its line out.
const RUN_TICKS: u32 = 40;
/// Time it runs on, so that its body leaves the middle of the line.
const DRAWING_TICKS: u32 = 240;
/// Time the other borg takes to be behind the line.
const CROSSING_TICKS: u32 = 240;
const LINE: &str = "special";

fn run() -> UnitCommand {
    UnitCommand {
        stick: Vec2::X,
        ..UnitCommand::default()
    }
}

/// Where the end of the line that follows the worm is.
fn end_of_line(duel: &Duel) -> Vec3 {
    let line = duel.battle.projectiles().first();
    line.expect("the line is out").position
}

/// Health the other borg loses while it runs through a place.
fn crossing(duel: &mut Duel, place: Vec3) -> f32 {
    let (victim, state) = (duel.victim, duel.state(duel.victim));
    let (health, way) = (state.health, place - state.position);
    let run = UnitCommand {
        stick: Vec2::Y,
        view: Heading::of(Vec2::new(way.x, way.z)),
        ..UnitCommand::default()
    };
    for _ in 0..CROSSING_TICKS {
        let command = |unit| {
            if unit == victim {
                run
            } else {
                UnitCommand::default()
            }
        };
        duel.battle.advance(command).expect("no script fails");
    }
    health - duel.state(victim).health
}

#[test]
fn a_line_only_strikes_once_the_worm_has_let_it_go() {
    let press = UnitCommand {
        special: true,
        ..UnitCommand::default()
    };
    for library in libraries() {
        for borg in WORMS {
            for lets_go in [false, true] {
                let mut battle = battle(library);
                let mut unit = |name: &str| spawn(library, &mut battle, &name.parse().expect("a valid name"));
                let (worm, runner) = (unit(borg), unit(RUNNER));
                let mut duel = Duel::against(battle, worm, runner, DISTANCE);
                let count = duel.state(duel.fighter).ammunition[LINE].count;
                duel.run(RUN_TICKS, |_| run());
                duel.run(1, |_| press);
                let start = end_of_line(&duel);
                duel.run(DRAWING_TICKS, |_| run());
                assert!(duel.state(duel.fighter).held.contains(LINE), "{borg}");
                assert_eq!(duel.state(duel.fighter).ammunition[LINE].count, count, "{borg}");
                if lets_go {
                    duel.run(1, |_| press);
                    assert_eq!(
                        duel.state(duel.fighter).ammunition[LINE].count,
                        count - 1,
                        "{borg}"
                    );
                }
                let end = end_of_line(&duel);
                let damage = crossing(&mut duel, start.midpoint(end));
                assert_eq!(
                    damage > 0.0,
                    lets_go,
                    "{borg} costs {damage} with a line from {start} to {end}, the runner being at {}",
                    duel.state(duel.victim).position
                );
            }
        }
    }
}

#[test]
fn sparks_run_along_a_line_once_the_worm_has_let_it_go() {
    let press = UnitCommand {
        special: true,
        ..UnitCommand::default()
    };
    for library in libraries() {
        for borg in WORMS {
            let mut battle = battle(library);
            let mut unit = |name: &str| spawn(library, &mut battle, &name.parse().expect("a valid name"));
            let (worm, runner) = (unit(borg), unit(RUNNER));
            let mut duel = Duel::against(battle, worm, runner, DISTANCE);
            duel.run(1, |_| press);
            duel.run(RUN_TICKS, |_| run());
            let sparks = |duel: &Duel| {
                let line = duel.battle.projectiles().first().expect("the line is out");
                let definition = line.definition().expect("the borg has it");
                let ends = [line.position, line.tail.expect("it has a beginning")];
                let length = ends[0].distance(ends[1]);
                let sparks = line.pieces(1.0).skip(definition.own_pieces().count());
                let places = sparks.map(|spark| Vec3::from(spark.placement.translation));
                places
                    .inspect(|place| {
                        let way = ends.map(|end| end.distance(*place));
                        assert!(
                            (way[0] + way[1] - length).abs() < 1.0,
                            "{borg}: {place} is off the line"
                        );
                    })
                    .count()
            };
            assert_eq!(sparks(&duel), 0, "{borg}");
            duel.run(1, |_| press);
            duel.run(8, |_| run());
            assert!(sparks(&duel) > 0, "{borg}");
        }
    }
}
