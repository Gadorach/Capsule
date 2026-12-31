//! The attacks that do something for the ally the unit aims at.

use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Battle;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::{UnitId, UnitState};
use glam::Vec3;

use crate::support::{Spawner, battle, libraries};

/// The borgs that ride their syringe.
const NURSES: [&str; 4] = ["pl0900", "pl0906", "pl0908", "pl090d"];
/// The borgs whose spells do something good.
const WITCHES: [&str; 2] = ["pl0902", "pl0909"];
const PATIENT: &str = "pl0000";
const LANDING_TICKS: u32 = 120;
/// Ticks in which the unit turns to its ally before it attacks.
const TURN_TICKS: u32 = 30;
/// Ticks enough for the longest of these attacks.
const LONG_TICKS: u32 = 400;

/// A nurse and an ally at a distance behind it, and an enemy far away on the other side.
struct Ward {
    battle: Battle,
    nurse: UnitId,
    patient: UnitId,
    enemy: UnitId,
}

impl Ward {
    fn new(library: &ContentLibrary, nurse: &str, distance: f32) -> Self {
        let mut battle = battle(library);
        let mut spawner = Spawner::new(library);
        let mut place = |name: &str, team, position| {
            let mut unit = spawner.spawn(&mut battle, &name.parse().expect("a valid name"));
            unit.team = team;
            unit.position += position;
            battle.spawn(unit).expect("a borg that starts")
        };
        let mut ward = Self {
            nurse: place(nurse, 0, Vec3::ZERO),
            patient: place(PATIENT, 0, Vec3::NEG_Z * distance),
            enemy: place(PATIENT, 1, Vec3::Z * 1500.0),
            battle,
        };
        for _ in 0..LANDING_TICKS {
            ward.advance(UnitCommand::default());
        }
        ward
    }

    fn advance(&mut self, command: UnitCommand) {
        let nurse = self.nurse;
        let commands = |unit| {
            if unit == nurse {
                command
            } else {
                UnitCommand::default()
            }
        };
        self.battle.advance(commands).expect("no script fails");
    }

    fn state(&self, unit: UnitId) -> &UnitState {
        self.battle.unit(unit).expect("the unit").state()
    }

    /// The sequences the nurse plays when it uses its special at its ally, until that one is healed.
    fn heals(&mut self) -> Option<Vec<String>> {
        let mut sequences: Vec<String> = Vec::new();
        for tick in 0..LONG_TICKS {
            self.advance(UnitCommand {
                ally_target: true,
                special: (TURN_TICKS..TURN_TICKS + 2).contains(&tick),
                ..UnitCommand::default()
            });
            let sequence = self
                .state(self.nurse)
                .body
                .sequence
                .name
                .clone()
                .unwrap_or_default()
                .to_string();
            if sequences.last() != Some(&sequence) {
                sequences.push(sequence);
            }
            let hit = self.state(self.patient).hit.as_ref();
            if hit.is_some_and(|hit| hit.strike.heals && hit.attacker == self.nurse) {
                return Some(sequences);
            }
        }
        None
    }
}

#[test]
fn a_nurse_heals_the_ally_it_aims_at() {
    for library in libraries() {
        for nurse in NURSES {
            let mut near = Ward::new(library, nurse, 250.0);
            let sequences = near.heals();
            assert!(
                sequences
                    .as_ref()
                    .is_some_and(|played| played.iter().any(|name| name == "special_3")),
                "{nurse} near its ally: {sequences:?}"
            );
            let mut far = Ward::new(library, nurse, 900.0);
            let sequences = far.heals();
            assert!(
                sequences
                    .as_ref()
                    .is_some_and(|played| played.iter().any(|name| name == "special_0")),
                "{nurse} far from its ally: {sequences:?}"
            );
            assert!(far.state(far.enemy).hit.is_none());
        }
    }
}

#[test]
fn a_spell_goes_to_the_ally_it_is_cast_at() {
    for library in libraries() {
        for witch in WITCHES {
            let mut ward = Ward::new(library, witch, 500.0);
            let is_changed = (0..LONG_TICKS).any(|tick| {
                ward.advance(UnitCommand {
                    ally_target: true,
                    special: (TURN_TICKS..TURN_TICKS + 2).contains(&tick),
                    ..UnitCommand::default()
                });
                !ward.state(ward.patient).conditions.is_empty()
            });
            assert!(is_changed, "{witch}");
            assert!(ward.state(ward.enemy).conditions.is_empty(), "{witch}");
        }
    }
}

/// The borg whose wire links it to the one it strikes.
const LINKER: &str = "pl0404";
const WIRE: &str = "special";
/// Ticks a wire holds an ally for.
const FRIENDLY_LINK_TICKS: usize = 1200;
/// Ticks a wire flies for at most before it strikes, and stays after it holds an enemy.
const SHORT_LINK_TICKS: usize = 120;

/// The ticks a wire shot at an ally or at an enemy is there for, and the health this one loses.
fn link(library: &ContentLibrary, is_ally: bool) -> (usize, f32) {
    let mut ward = Ward::new(library, LINKER, 600.0);
    let struck = if is_ally { ward.patient } else { ward.enemy };
    let health = ward.state(struck).health;
    let mut ticks = 0;
    for tick in 0..2 * FRIENDLY_LINK_TICKS as u32 {
        ward.advance(UnitCommand {
            ally_target: is_ally,
            special: (TURN_TICKS..TURN_TICKS + 2).contains(&tick),
            ..UnitCommand::default()
        });
        let mut things = ward.battle.projectiles().iter();
        ticks += usize::from(things.any(|thing| thing.name == WIRE));
    }
    (ticks, health - ward.state(struck).health)
}

#[test]
fn a_wire_holds_an_ally_for_a_long_time_and_shocks_an_enemy_at_once() {
    for library in libraries() {
        let (friendly_ticks, _) = link(library, true);
        assert!(friendly_ticks > FRIENDLY_LINK_TICKS, "{friendly_ticks}");
        let (ticks, lost) = link(library, false);
        assert!((1..SHORT_LINK_TICKS).contains(&ticks), "{ticks}");
        assert!(lost > 0.0);
    }
}
