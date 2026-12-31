//! Which units leave the floor, and which ones stop falling, when something pulls or pushes them.

use capsule_content::definition::borg::BorgDefinition;
use capsule_content::library::ContentLibrary;
use capsule_simulation::angle::Heading;
use capsule_simulation::battle::UnitSpawn;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitId;
use glam::{Vec2, Vec3};

use crate::duel::Duel;
use crate::edges::ledge;
use crate::shooting::{SHOOTER, Shot, shooter_of};
use crate::support::{Spawner, battle, battle_in, libraries};

/// A machine that lets its hull down at the end of a link, and what stands right below it.
const HELICOPTER: &str = "pl0d02";
const PREY: &str = "pl0600";
/// How high the machine starts above its prey, before it goes up.
const HOOK_HEIGHT: f32 = 1500.0;
/// Time that is enough to charge any attack.
const CHARGE_TICKS: u32 = 400;
/// Ticks in which the hull goes down and pulls its prey for some time, without reaching the machine.
const HOOK_TICKS: u32 = 60;
/// How high the prey is taken in this time, at least.
const LIFT: f32 = 700.0;
/// How far from the hull nothing is taken by it.
const OUT_OF_REACH: f32 = 4000.0;
/// How many times less the machine comes down, at least.
const RESISTANCE: f32 = 2.5;
/// A borg that pulls the others with a magnet, and the ticks its magnet is there for at most.
const MAGNET: &str = "pl0405";
const MAGNET_TICKS: u32 = 200;
/// Distance of a unit that is pulled for some time before it is near.
const PULLED_DISTANCE: f32 = 800.0;
/// Distance of a unit that is blown away.
const BLOWN_DISTANCE: f32 = 300.0;
/// Depth of a floor that nothing reaches.
const ABYSS: f32 = 8000.0;
/// Distance to the edge of what pulls or pushes from the top of a cliff.
const BRINK: f32 = 50.0;
/// Ticks after which a borg stands on the floor.
const STANDING_TICKS: u32 = 100;
/// Ticks for which a unit falls: more than a hundred, when nothing holds it.
const FALL_TICKS: u32 = 18;

fn usual(library: &ContentLibrary, name: &str) -> BorgDefinition {
    library.borgs[&name.parse().expect("a valid name")].clone()
}

/// How far a unit falls beyond the edge of a cliff, from some place, when a borg on it has started something before.
fn fall(library: &ContentLibrary, borg: BorgDefinition, start: (UnitCommand, u32), place: Vec3) -> f32 {
    let (command, ticks) = start;
    let mut battle = battle_in(library, ledge([0.0, -ABYSS]));
    let mut spawner = Spawner::new(library);
    let id = SHOOTER.parse().expect("a valid name");
    let puller = UnitSpawn {
        position: -Vec3::Z * BRINK,
        facing: Heading::of(Vec2::Y),
        ..spawner.spawn_borg(&battle, &id, borg)
    };
    let falling = UnitSpawn {
        position: place,
        team: 1,
        ..spawner.spawn(&mut battle, &id)
    };
    battle.spawn(puller).expect("a borg that starts");
    let mut advance = |ticks: u32, command: UnitCommand| {
        for _ in 0..ticks {
            battle.advance(|_| command).expect("no script fails");
        }
    };
    advance(STANDING_TICKS, UnitCommand::default());
    advance(1, command);
    advance(ticks, UnitCommand::default());
    let falling = battle.spawn(falling).expect("a borg that starts");
    for _ in 0..FALL_TICKS {
        battle
            .advance(|_| UnitCommand::default())
            .expect("no script fails");
    }
    place.y - battle.unit(falling).expect("the unit").state().position.y
}

/// What the hull of a machine does to it and to its prey.
struct Hooking {
    /// How high the prey has gone.
    rise: f32,
    /// How far down the machine has come, from the highest place it has reached.
    descent: f32,
    /// The vertical speed of the prey in the end.
    prey_speed: f32,
}

/// Lets the hull of a machine down, with its prey at a distance from the place right below it.
fn hooking(library: &ContentLibrary, distance: f32) -> Hooking {
    let mut battle = battle(library);
    let mut spawner = Spawner::new(library);
    let prey = spawner.spawn(&mut battle, &PREY.parse().expect("a valid name"));
    let machine = spawner.spawn(&mut battle, &HELICOPTER.parse().expect("a valid name"));
    let machine = UnitSpawn {
        position: machine.position + Vec3::Y * HOOK_HEIGHT,
        ..machine
    };
    let mut duel = Duel::against(battle, machine, prey, distance);
    duel.run(CHARGE_TICKS, |tick| UnitCommand {
        jump: true,
        special: tick + 1 < CHARGE_TICKS,
        ..UnitCommand::default()
    });
    let height = |unit: UnitId, duel: &Duel| duel.state(unit).position.y;
    let (machine, prey) = (duel.fighter, duel.victim);
    let floor = height(prey, &duel);
    let mut top = height(machine, &duel);
    for _ in 0..HOOK_TICKS {
        duel.run(1, |_| UnitCommand::default());
        top = top.max(height(machine, &duel));
    }
    Hooking {
        rise: height(prey, &duel) - floor,
        descent: top - height(machine, &duel),
        prey_speed: duel.state(prey).vertical_speed,
    }
}

#[test]
fn a_hook_lifts_the_unit_right_below_it() {
    for library in libraries() {
        let hooked = hooking(library, 0.0);
        // The machine comes down by itself too, since it does not hold itself up while its hull is out.
        let alone = hooking(library, OUT_OF_REACH);
        assert!(hooked.rise > LIFT, "{}", hooked.rise);
        // The one in the air resists twice as much as the one on the floor.
        let pulled = hooked.descent - alone.descent;
        assert!(hooked.rise > pulled * RESISTANCE, "{} {pulled}", hooked.rise);
        // As long as it is pulled, nothing makes it fall.
        assert!(hooked.prey_speed >= 0.0);
    }
}

#[test]
fn a_magnet_drags_a_unit_along_the_floor() {
    for library in libraries() {
        let magnet = MAGNET.parse().expect("a valid name");
        let mut duel = Duel::new(library, &magnet, PULLED_DISTANCE);
        duel.run(1, |_| UnitCommand {
            special: true,
            ..UnitCommand::default()
        });
        for tick in 0..MAGNET_TICKS {
            duel.run(1, |_| UnitCommand::default());
            let state = duel.state(duel.victim);
            assert!(state.grounded, "{} after {tick} ticks", state.position);
        }
    }
}

#[test]
fn a_magnet_and_a_gale_hold_a_unit_that_falls() {
    for library in libraries() {
        let special = UnitCommand {
            special: true,
            ..UnitCommand::default()
        };
        let below = Vec3::new(0.0, -100.0, PULLED_DISTANCE);
        let fallen = fall(library, usual(library, MAGNET), (special, 20), below);
        assert!(fallen < 0.0, "{fallen}");
        let attack = UnitCommand {
            attack: true,
            ..UnitCommand::default()
        };
        let above = Vec3::new(0.0, 100.0, BLOWN_DISTANCE);
        let gale = shooter_of(library, Shot("pl0b03", "gale"));
        let fallen = fall(library, gale, (attack, 15), above);
        assert!(fallen < 20.0, "{fallen}");
    }
}
