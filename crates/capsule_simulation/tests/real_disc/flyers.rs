//! The attacks of the flying machines, against something that stands under them.

use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;
use glam::Vec3;

use crate::duel::Duel;
use crate::support::{battle, libraries, spawn};

/// Ticks an attack takes at most, with what it launches.
const LONGEST_ATTACK: u32 = 1200;
/// What stands on the ground and does nothing.
const TARGET: &str = "pl0600";
/// Machines, the button they press once, and the distance of their target on the ground.
const ATTACKS: [(&str, Button, f32); 22] = [
    ("pl0d00", Button::Attack, 1200.0),
    ("pl0d00", Button::Special, 1600.0),
    ("pl0d01", Button::Attack, 400.0),
    ("pl0d01", Button::Special, 1200.0),
    ("pl0d02", Button::Attack, 1200.0),
    ("pl0d02", Button::Special, 1200.0),
    ("pl0d03", Button::Attack, 1200.0),
    ("pl0d03", Button::Special, 800.0),
    ("pl0d04", Button::Attack, 1200.0),
    ("pl0d04", Button::Special, 400.0),
    ("pl0d05", Button::Attack, 1200.0),
    ("pl0d05", Button::Special, 1200.0),
    ("pl0e00", Button::Attack, 1800.0),
    ("pl0e00", Button::Special, 1800.0),
    ("pl0e01", Button::Attack, 1800.0),
    ("pl0e01", Button::Special, 400.0),
    ("pl0e02", Button::Attack, 1200.0),
    ("pl0e02", Button::Special, 0.0),
    ("pl0e03", Button::Attack, 1800.0),
    ("pl0e03", Button::Special, 5000.0),
    ("pl0e05", Button::Attack, 1800.0),
    ("pl0e05", Button::Special, 1800.0),
];

/// A button of the player.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Button {
    /// The one of the shots.
    Attack,
    /// The one of the special attack.
    Special,
}

/// A machine, and what stands on the ground at a distance from it, once it has something for its special attack.
fn duel(library: &ContentLibrary, borg: &str, distance: f32, button: Button) -> Duel {
    let mut battle = battle(library);
    let mut spawned = |name: &str| spawn(library, &mut battle, &name.parse().expect("a valid name"));
    let (fighter, victim) = (spawned(borg), spawned(TARGET));
    let mut duel = Duel::against(battle, fighter, victim, distance);
    let special = &library.borgs[&borg.parse().expect("a valid name")].ammunition["special"];
    if button == Button::Special && special.initial == 0 {
        duel.run(special.reload_ticks, |_| UnitCommand::default());
    }
    duel
}

/// Lets the machine press a button once, then calls `watch` after each tick.
fn press(duel: &mut Duel, button: Button, mut watch: impl FnMut(&Duel)) {
    let released = UnitCommand {
        view: duel.state(duel.fighter).facing,
        ..UnitCommand::default()
    };
    let pressed = UnitCommand {
        attack: button == Button::Attack,
        special: button == Button::Special,
        ..released
    };
    for tick in 0..LONGEST_ATTACK {
        duel.run(1, |_| if tick == 0 { pressed } else { released });
        watch(duel);
    }
}

/// Health the target loses when a machine presses a button once.
fn damage(library: &ContentLibrary, borg: &str, button: Button, distance: f32) -> f32 {
    let mut duel = duel(library, borg, distance, button);
    let health = duel.state(duel.victim).health;
    press(&mut duel, button, |_| {});
    health - duel.state(duel.victim).health
}

#[test]
fn flying_machines_hurt_what_stands_on_the_ground() {
    let mut misses = Vec::new();
    for library in libraries() {
        for (borg, button, distance) in ATTACKS {
            if damage(library, borg, button, distance) <= 0.0 {
                misses.push(format!("{borg} with {button:?}"));
            }
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

#[test]
fn a_launched_fighter_that_comes_down_on_a_floor_is_gone() {
    /// A ship that launches a fighter, which comes back to its target over a table.
    const SHIP: &str = "pl0e03";
    /// Where the target stands at the foot of that table.
    const FOOT_OF_THE_TABLE: f32 = 1800.0;
    /// Height over the floor from which the fighter reaches it in one tick at most.
    const CLOSE: f32 = 20.0;
    let fighter = |duel: &Duel| {
        let mut things = duel.battle.projectiles().iter();
        things
            .find(|thing| thing.name == "special")
            .map(|thing| thing.position)
    };
    for library in libraries() {
        let mut duel = duel(library, SHIP, FOOT_OF_THE_TABLE, Button::Special);
        let mut last = None;
        press(&mut duel, Button::Special, |duel| last = fighter(duel).or(last));
        let last = last.expect("a launched fighter");
        assert_eq!(fighter(&duel), None, "it still flies at {last}");
        let floor = duel.battle.arena().floor_at(last.x, last.z, f32::MAX).height;
        assert!(
            (last.y - floor).abs() <= CLOSE,
            "gone at {last} over a floor at {floor}"
        );
    }
}

#[test]
fn a_line_stops_at_the_ground_where_blasts_rise() {
    /// A saucer, and how far from it something stands that its line does not touch.
    const SAUCER: &str = "pl0d03";
    const FAR: f32 = 4000.0;
    /// Distance between a blast and the end of the line at most.
    const CLOSE: f32 = 1.0;
    let places = |duel: &Duel, name: &str| -> Vec<Vec3> {
        let things = duel.battle.projectiles().iter();
        let named = things.filter(|thing| thing.name.starts_with(name));
        named.map(|thing| thing.position).collect()
    };
    for library in libraries() {
        let mut duel = duel(library, SAUCER, FAR, Button::Special);
        let ground = duel.state(duel.victim).position.y;
        let (mut ends, mut blasts) = (Vec::new(), Vec::new());
        press(&mut duel, Button::Special, |duel| {
            ends.extend(places(duel, "special"));
            blasts.extend(places(duel, "ground_blast"));
        });
        assert!(!blasts.is_empty());
        for blast in blasts {
            assert!((blast.y - ground).abs() < CLOSE, "{blast}");
            assert!(ends.iter().any(|end| end.distance(blast) < CLOSE), "{blast}");
        }
    }
}
