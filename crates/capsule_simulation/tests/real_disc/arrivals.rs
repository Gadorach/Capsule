//! Where the borgs come, and what takes the place of those that are defeated.

use std::collections::BTreeSet;

use capsule_content::definition::battle::{
    BattleEnding, CommanderPlan, Place, StartPlan, TeamPlan, WaveAct, WaveStep,
};
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::arena::Arena;
use capsule_simulation::battle::{Battle, BattleEvent, UnitSpawn};
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::{UnitId, UnitSound};
use glam::{Vec3, Vec3Swizzles as _};

use crate::support::{Spawner, battle_in, libraries, libraries_with, member, mission_with, with_frail};

/// A plane, which only comes back at the places of the stage.
const PLANE: &str = "pl0e00";
/// A borg that finds others and is found by them.
const NINJA: &str = "pl0000";
/// A stage with something in its middle.
const RINGED_STAGE: &str = "st10";
/// A mission whose plan is replaced.
const MISSION: &str = "mission_001";
const TICKS: u32 = 6000;
/// Ticks in which the machine has chosen again who it fights.
const CHOICE_TICKS: u32 = 300;
/// Distance between the middle of the stage and the enemy.
const GAP: f32 = 3000.0;
/// How far a unit goes in a tick.
const NEAR: f32 = 60.0;

fn id(name: &str) -> DefinitionId {
    name.parse().expect("a valid name")
}

/// Where a borg that falls at the first hit comes back, at the places of the stage only or not.
fn returns(library: &ContentLibrary, returns_at_places: bool) -> Vec<Vec3> {
    let margins = library.rules.values().next().expect("rules").into();
    let stage = &library.stages[&id(RINGED_STAGE)];
    let arena = Arena::load(&library.assets, stage, margins).expect("a valid stage");
    let mut battle = battle_in(library, arena);
    let mut spawner = Spawner::new(library);
    let (mind, _) = library.minds.first_key_value().expect("a mind");
    let mut frail = library.borgs[&id(NINJA)].clone();
    frail.returns_at_places = returns_at_places;
    for health in frail.health.values_mut().flatten() {
        *health = 1;
    }
    let victim = spawner.spawn_borg(&battle, &id(NINJA), frail);
    let hunter = spawner.spawn(&mut battle, &id(NINJA));
    let place = |unit: &UnitSpawn, x: f32| unit.position + Vec3::X * x;
    let victim = UnitSpawn {
        position: place(&victim, GAP),
        ..victim
    };
    let hunter = UnitSpawn {
        position: place(&hunter, GAP / 2.0),
        team: 1,
        mind: Some(mind.clone()),
        ..hunter
    };
    let victim = battle.spawn(victim).expect("a borg that starts");
    battle.spawn(hunter).expect("a borg that starts");
    let mut places = Vec::new();
    for _ in 0..TICKS {
        battle
            .advance(|_: UnitId| UnitCommand::default())
            .expect("no script fails");
        let has_come = battle.events().contains(&BattleEvent::Arrived { unit: victim });
        if has_come && let Some(unit) = battle.unit(victim) {
            places.push(unit.state().position);
        }
    }
    places
}

/// A battle of the ringed stage between the teams, which are never short of energy.
fn fight(library: &ContentLibrary, seed: u64, teams: [TeamPlan; 2]) -> Battle {
    mission_with(library, MISSION, seed, |plan| {
        plan.stage = id(RINGED_STAGE);
        plan.obstacles = None;
        plan.ending = BattleEnding::default();
        plan.teams = teams
            .map(|team| TeamPlan {
                has_energy: true,
                energy: Some(10_000.0),
                ..team
            })
            .to_vec();
    })
}

/// A team that a single commander leads.
fn led_by(borg: &str, place: [f32; 3], commander: CommanderPlan) -> TeamPlan {
    TeamPlan {
        commanders: vec![CommanderPlan {
            squad: vec![member(borg)],
            start: StartPlan {
                place: Place::At(place),
                ..commander.start
            },
            ..commander
        }],
        ..TeamPlan::default()
    }
}

#[test]
fn a_plane_can_start_at_the_places_of_the_stage() {
    const START: [f32; 3] = [0.0, 0.0, GAP];
    /// Enough battles for luck to choose each place.
    const BATTLES: u64 = 12;
    for library in libraries() {
        let given = &library.stages[&id(RINGED_STAGE)].returns.places[0];
        let start = |keeps_to_stage, seed| {
            let commander = CommanderPlan {
                start: StartPlan {
                    keeps_to_stage,
                    ..StartPlan::default()
                },
                ..CommanderPlan::default()
            };
            let teams = [
                led_by(PLANE, START, commander),
                led_by(NINJA, [0.0, 0.0, -GAP], CommanderPlan::default()),
            ];
            let battle = fight(library, seed, teams);
            let (_, plane) = battle.units().next().expect("a plane");
            plane.state().position
        };
        assert!(start(false, 0).xz().distance(Vec3::from_array(START).xz()) < NEAR);
        let taken: BTreeSet<_> = (0..BATTLES)
            .map(|seed| {
                let place = start(true, seed);
                let is_near = |given: &[f32; 3]| place.distance(Vec3::from_array(*given)) < NEAR;
                given.iter().position(is_near).expect("a place of the stage")
            })
            .collect();
        assert_eq!(taken, (0..given.len()).collect());
    }
}

#[test]
fn a_player_without_any_borg_left_goes_on_for_free_with_the_last_resort() {
    const LEVEL: i32 = 2;
    for library in libraries_with("none") {
        let library = with_frail(library, NINJA);
        let rules = library.rules.values().next().expect("rules");
        let last_resort = rules.force.last_resort.clone().expect("a borg");
        for outlives_squads in [true, false] {
            let player = CommanderPlan {
                is_player: true,
                level: LEVEL,
                ..CommanderPlan::default()
            };
            let machine = CommanderPlan {
                skill: 15,
                ..CommanderPlan::default()
            };
            let player = TeamPlan {
                outlives_squads,
                ..led_by(NINJA, [GAP, 0.0, 0.0], player)
            };
            let mut battle = fight(
                &library,
                0,
                [player, led_by(PLANE, [GAP, 0.0, GAP / 2.0], machine)],
            );
            let ids: Vec<UnitId> = battle.units().map(|(id, _)| id).collect();
            let [player, hunter] = ids[..] else {
                panic!("two units")
            };
            let run = |battle: &mut Battle| {
                battle
                    .advance(|_: UnitId| UnitCommand::default())
                    .expect("no script fails");
            };
            assert!(!battle.is_spent(player));
            let is_beaten = (0..TICKS).any(|_| {
                run(&mut battle);
                let is_loss = |event: &BattleEvent| matches!(event, BattleEvent::Defeated { unit, .. } if *unit == player);
                battle.events().iter().any(is_loss)
            });
            assert!(is_beaten);
            let energy = battle.teams()[&0].energy;
            let comes_back = (0..CHOICE_TICKS).any(|_| {
                run(&mut battle);
                battle.events().contains(&BattleEvent::Arrived { unit: player })
            });
            assert_eq!(comes_back, outlives_squads);
            assert!(battle.is_spent(player));
            if comes_back {
                let unit = battle.unit(player).expect("the last resort");
                assert_eq!(unit.spawn().profile.id, last_resort);
                assert_eq!((unit.spawn().level, unit.cost()), (LEVEL, 0.0));
                assert_eq!(battle.teams()[&0].energy, energy);
                // The attacks that have begun before end first.
                for _ in 0..CHOICE_TICKS {
                    run(&mut battle);
                }
                let shoots = (0..CHOICE_TICKS).any(|_| {
                    run(&mut battle);
                    battle.projectiles().iter().any(|shot| shot.owner == hunter)
                });
                assert!(!shoots, "the machine attacks the last resort");
            }
        }
    }
}

#[test]
fn a_silenced_battle_goes_on_without_any_voice() {
    const TICKS: u32 = 900;
    /// More units than any team has.
    const MANY: u32 = 100;
    let silence = WaveStep {
        delay: 0,
        wait: 0,
        most_units: MANY,
        most_special: MANY,
        act: WaveAct::Silence { commander: None },
    };
    for library in libraries() {
        let run = |waves| {
            let machine = || CommanderPlan {
                skill: 15,
                ..CommanderPlan::default()
            };
            let first = TeamPlan {
                waves,
                ..led_by(NINJA, [GAP, 0.0, 0.0], machine())
            };
            let mut battle = fight(library, 0, [first, led_by(NINJA, [GAP, 0.0, GAP], machine())]);
            let mut voices = 0;
            for _ in 0..TICKS {
                battle
                    .advance(|_: UnitId| UnitCommand::default())
                    .expect("no script fails");
                let heard = battle.sounds().iter().map(|heard| &heard.sound);
                voices += heard
                    .filter(|sound| matches!(sound, UnitSound::Said(_) | UnitSound::Words(_)))
                    .count();
            }
            let units = battle.units().map(|(_, unit)| unit.state().clone());
            (voices, units.collect::<Vec<_>>())
        };
        let (voices, units) = run(Vec::new());
        assert!(voices > 0);
        assert!(run(vec![vec![silence.clone()]]) == (0, units));
    }
}

#[test]
fn some_borgs_only_come_back_at_the_places_of_the_stage() {
    for library in libraries() {
        let given = Vec3::from_array(library.stages[&id(RINGED_STAGE)].returns.places[0][0]);
        let places = returns(library, library.borgs[&id(PLANE)].returns_at_places);
        assert!(!places.is_empty());
        for place in places {
            assert!(place.distance(given) < NEAR, "{place} instead of {given}");
        }
    }
}

#[test]
fn nobody_comes_back_in_the_middle_of_the_ringed_stage() {
    /// Distance from the middle of the stage, a tick after the arrival.
    const CLEARING: f32 = 2800.0 - NEAR;
    for library in libraries() {
        let places = returns(library, library.borgs[&id(NINJA)].returns_at_places);
        assert!(!places.is_empty());
        for place in places {
            assert!(place.xz().length() > CLEARING, "{place}");
        }
    }
}
