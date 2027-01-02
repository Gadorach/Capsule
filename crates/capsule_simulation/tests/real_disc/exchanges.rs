//! A player calls another borg of its squad while the one that fights is still well.

use std::collections::BTreeMap;

use capsule_content::definition::battle::SquadMember;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_content::modification::ContentChoices;
use capsule_simulation::battle::{Battle, BattleEvent};
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::{UnitId, UnitState};

use crate::support::{libraries, libraries_chosen, member, mission, mission_with};

const MISSION: &str = "mission_002";
const SQUAD: [&str; 3] = ["pl0000", "pl0100", "pl0600"];
/// Ticks in which every borg reaches the ground, and those of an exchange.
const LONGEST: u32 = 600;
/// How far a borg can fall or slide while it leaves, then while the next one comes.
const NEAR: f32 = 5.0;

/// Ticks of a battle that is compared to another one.
const BATTLE_TICKS: u32 = 1800;
/// Ticks in which a borg would leave.
const CALL_TICKS: u32 = 60;

struct Player {
    battle: Battle,
    unit: UnitId,
}

impl Player {
    fn state(&self) -> &UnitState {
        self.battle.unit(self.unit).expect("the player").state()
    }

    fn run(&mut self, command: UnitCommand) {
        let player = self.unit;
        let asked = |unit| {
            if unit == player {
                command
            } else {
                UnitCommand::default()
            }
        };
        self.battle.advance(asked).expect("no script fails");
    }

    /// The borg that fights, those that wait and the choice among them.
    fn squad(&self) -> (&str, Vec<&str>, Option<usize>) {
        let unit = self.battle.unit(self.unit).expect("the player");
        let waiting = self.battle.waiting(self.unit);
        (
            unit.profile().id.as_str(),
            waiting.map(|spawn| spawn.profile.id.as_str()).collect(),
            self.battle.chosen(self.unit),
        )
    }

    /// Asks for the exchange until the next borg is there, and gives what the one that leaves was.
    fn exchange(&mut self) -> UnitState {
        let command = UnitCommand {
            exchange: true,
            ..UnitCommand::default()
        };
        let arrived = BattleEvent::Arrived { unit: self.unit };
        let mut before = self.state().clone();
        for _ in 0..LONGEST {
            self.run(command);
            if self.battle.events().contains(&arrived) {
                return before;
            }
            before = self.state().clone();
        }
        panic!("nobody comes: {}", before.body.action);
    }

    fn rest(&mut self) {
        for _ in 0..LONGEST {
            let state = self.state();
            if state.arrival.is_none() && state.grounded && state.body.action == "idle" {
                return;
            }
            self.run(UnitCommand::default());
        }
        panic!("the borg never stands: {}", self.state().body.action);
    }
}

/// Every disc once the player has turned off what lets the borgs be called.
fn libraries_without_addition() -> Vec<ContentLibrary> {
    let choices = ContentChoices {
        additions: BTreeMap::from([("borg_switch".parse().expect("a valid name"), false)]),
        ..ContentChoices::default()
    };
    libraries_chosen("none", &choices)
}

/// The units, but for what tells whether their players can call another one.
fn units(battle: &Battle) -> impl Iterator<Item = UnitState> {
    battle.units().map(|(_, unit)| {
        let mut state = unit.state().clone();
        state.has_reserve = false;
        state
    })
}

#[test]
fn exchanges_with_and_without_reserve_maps_keep_the_same_state() {
    for library in libraries() {
        let [mut cold, mut ready] = [false, true].map(|prepare| {
            let mut battle = mission(library, MISSION, &SQUAD, 1);
            if prepare {
                assert!(battle.prepare_reserves(16) >= 2);
            }
            let (unit, _) = battle.units().next().unwrap();
            Player { battle, unit }
        });
        for _ in 0..3 {
            cold.rest();
            ready.rest();
            assert_eq!(cold.battle.digest(), ready.battle.digest());
            assert_eq!(cold.exchange(), ready.exchange());
            assert_eq!(cold.battle.digest(), ready.battle.digest());
        }
    }
}

#[test]
fn a_borg_gives_its_place_to_the_one_the_player_has_chosen() {
    for library in libraries() {
        let battle = mission(library, MISSION, &SQUAD, 1);
        let (unit, _) = battle.units().next().expect("the player");
        let mut player = Player { battle, unit };
        player.rest();
        assert_eq!(player.squad(), ("pl0000", vec!["pl0100", "pl0600"], Some(0)));
        player.run(UnitCommand {
            next_reserve: true,
            ..UnitCommand::default()
        });
        assert_eq!(player.squad().2, Some(1));
        let everywhere = player.battle.sounds().iter();
        let everywhere = everywhere.filter(|heard| heard.unit.is_none() && heard.position.is_none());
        assert_eq!(everywhere.count(), 1);
        let ninja = player.exchange();
        assert!(!ninja.is_defeated);
        assert_eq!(player.squad(), ("pl0600", vec!["pl0000", "pl0100"], Some(0)));
        let place = player.state();
        assert!(place.position.distance(ninja.position) < NEAR);
        let [old, new] = ["pl0000", "pl0600"].map(|id| {
            let borg = &library.borgs[&id.parse::<DefinitionId>().expect("a valid name")];
            borg.body.height
        });
        let first_size = (old / new).min(1.0);
        assert!(
            (place.size - first_size).abs() < 1e-3,
            "{} is not {first_size}",
            place.size
        );
        assert!((place.facing.degrees() - ninja.facing.degrees()).abs() < 1e-3);
        player.rest();
        player.exchange();
        assert_eq!(player.squad().0, "pl0000");
        assert_eq!(player.state().health, ninja.health);
        assert_eq!(player.state().maximum_health, ninja.maximum_health);
        assert!(player.battle.fought(unit).eq([0, 2]));
    }
}

#[test]
fn the_borgs_keep_the_hit_points_they_come_with() {
    const LEFT: [Option<u32>; 3] = [Some(41), None, Some(17)];
    for library in libraries() {
        let battle = mission_with(library, MISSION, 1, |plan| {
            let player = &mut plan.teams[0].commanders;
            player.truncate(1);
            player[0].squad = SQUAD
                .iter()
                .zip(LEFT)
                .map(|(borg, health)| SquadMember {
                    health,
                    ..member(borg)
                })
                .collect();
        });
        let (unit, _) = battle.units().next().expect("the player");
        let mut player = Player { battle, unit };
        let own = library.borgs[&"pl0000".parse().expect("a valid name")].health_at("normal", 0);
        assert_eq!(player.state().health, 41.0);
        assert_eq!(player.state().maximum_health, own.expect("hit points") as f32);
        assert_eq!(player.battle.squad_health(unit)[1..], [None, Some(17.0)]);
        player.rest();
        player.run(UnitCommand {
            next_reserve: true,
            ..UnitCommand::default()
        });
        let ninja = player.exchange();
        assert_eq!(player.state().health, 17.0);
        let left = player.battle.squad_health(unit);
        assert_eq!(left[..2], [Some(ninja.health), None]);
        assert!((left[2].expect("a wounded borg") - 17.0).abs() < 1e-3);
    }
}

#[test]
fn a_battle_is_the_same_without_the_addition_when_nobody_is_called() {
    for (library, plain) in libraries().iter().zip(&libraries_without_addition()) {
        let mut battle = mission(library, MISSION, &SQUAD, 1);
        let mut without = mission(plain, MISSION, &SQUAD, 1);
        for tick in 0..BATTLE_TICKS {
            for battle in [&mut battle, &mut without] {
                battle
                    .advance(|_| UnitCommand::default())
                    .expect("no script fails");
            }
            assert!(units(&battle).eq(units(&without)), "on tick {tick}");
            assert_eq!(battle.events(), without.events(), "on tick {tick}");
        }
    }
}

#[test]
fn nobody_is_called_without_the_addition() {
    for library in &libraries_without_addition() {
        let battle = mission(library, MISSION, &SQUAD, 1);
        let (unit, _) = battle.units().next().expect("the player");
        let mut player = Player { battle, unit };
        player.rest();
        player.run(UnitCommand {
            next_reserve: true,
            ..UnitCommand::default()
        });
        for _ in 0..CALL_TICKS {
            player.run(UnitCommand {
                exchange: true,
                ..UnitCommand::default()
            });
            assert!(player.state().departure.is_none());
        }
        assert_eq!(player.squad(), ("pl0000", vec!["pl0100", "pl0600"], None));
    }
}
