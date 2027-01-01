//! What some strikes make a unit do, besides stepping back and falling.

use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::borg::combat::{RollStyle, Shape};
use capsule_content::library::ContentLibrary;
use capsule_simulation::angle::Heading;
use capsule_simulation::battle::Battle;
use capsule_simulation::input::UnitCommand;
use glam::Vec2;

use crate::duel::Duel;
use crate::support::{Spawner, battle, libraries};

/// Distance between the two borgs.
const DISTANCE: f32 = 700.0;
/// Ticks a shot takes at most to touch its target.
const LONGEST_SHOT: u32 = 240;
/// A borg that shoots, and that withstands nothing.
const SHOOTER: &str = "pl0406";
/// A borg that surrounds itself with a barrier.
const PROTECTED: &str = "pl0302";

/// What a test changes in a borg of the disc.
type Change<'a> = &'a dyn Fn(&mut BorgDefinition);

/// Two borgs of the disc, changed before they start.
fn duel(library: &ContentLibrary, borgs: [(&str, Change); 2]) -> Duel {
    let battle: Battle = battle(library);
    let mut spawner = Spawner::new(library);
    let [fighter, victim] = borgs.map(|(name, change)| {
        let id = name.parse().expect("a valid name");
        let mut borg = library.borgs[&id].clone();
        change(&mut borg);
        spawner.spawn_borg(&battle, &id, borg)
    });
    Duel::against(battle, fighter, victim, DISTANCE)
}

#[test]
fn a_strike_that_heals_lifts_its_target_before_it_comes_down() {
    for library in libraries() {
        let heals = |borg: &mut BorgDefinition| {
            borg.strikes.values_mut().for_each(|strike| strike.heals = true);
        };
        let mut duel = duel(library, [(SHOOTER, &heals), (SHOOTER, &|_| {})]);
        let height = duel.state(duel.victim).position.y;
        let shot = UnitCommand {
            attack: true,
            ..UnitCommand::default()
        };
        duel.run(1, |_| shot);
        let is_healed = |duel: &Duel| duel.state(duel.victim).body.role == "healed";
        let starts = (0..LONGEST_SHOT).any(|_| {
            duel.run(1, |_| UnitCommand::default());
            is_healed(&duel)
        });
        assert!(starts);
        duel.run(100, |_| UnitCommand::default());
        let lift = duel.state(duel.victim).position.y - height;
        assert!(is_healed(&duel) && (45.0..=52.0).contains(&lift), "{lift}");
        duel.run(300, |_| UnitCommand::default());
        let state = duel.state(duel.victim);
        assert!(state.body.role == "idle" && (state.position.y - height).abs() < 1.0);
    }
}

#[test]
fn a_hit_that_is_too_much_for_a_guard_makes_the_unit_step_back_behind_it() {
    for library in libraries() {
        for (holds_guard, reactions) in [(true, 0), (false, 1)] {
            let frail = |borg: &mut BorgDefinition| {
                borg.resilience.poise = 1.0;
                borg.resilience.keeps_guard = true;
                if !holds_guard {
                    borg.extra.remove("holds_guard");
                }
            };
            let mut duel = duel(library, [(PROTECTED, &frail), (SHOOTER, &|_| {})]);
            let (protected, shooter) = (duel.fighter, duel.victim);
            let health = duel.state(protected).health;
            let mut flinches = 0;
            for tick in 0..LONGEST_SHOT {
                let command = |unit| UnitCommand {
                    special: unit == protected && tick == 0,
                    attack: unit == shooter && tick == 90,
                    ..UnitCommand::default()
                };
                let before = duel.state(protected).body.role == "flinch";
                duel.battle.advance(command).expect("no script fails");
                let layer = &duel.state(protected).body;
                if layer.role == "flinch" && !before {
                    flinches += 1;
                    assert_eq!(layer.sequence.name.as_deref(), Some("flinch_13"));
                }
            }
            assert_eq!(flinches, reactions);
            assert_eq!(duel.state(protected).health, health);
        }
    }
}

#[test]
fn knockdown_blocks_follow_up_shots_until_the_victim_stands() {
    for library in libraries() {
        for (forced, sideways) in [(false, false), (true, false), (false, true)] {
            let launch = |borg: &mut BorgDefinition| {
                borg.ranges.near = 0.;
                for strike in borg.strikes.values_mut() {
                    strike.damage = 1.;
                    strike.imbalance = 1.;
                    strike.stagger = 200.;
                    strike.reaction.knocks_down = true;
                    strike.reaction.is_forced = forced;
                    strike.reaction.is_sideways = sideways;
                    strike.reaction.is_high = true;
                    strike.push_rise = 90.;
                }
            };
            // Place every shot inside the victim's hurt volume, even while prone.
            let widen = |borg: &mut BorgDefinition| {
                borg.hurt_volumes[0].shape = Shape::Sphere {
                    radius: DISTANCE * 3.,
                };
            };
            let mut duel = duel(library, [("pl0000", &launch), ("pl0000", &widen)]);
            let victim = duel.victim;
            let initial = duel.state(victim).health;
            let mut after_hit = initial;
            let mut down = false;
            let mut fired = false;
            let mut stood = false;
            for tick in 0..600 {
                let before = duel.state(duel.fighter).ammunition["shot"].count;
                duel.run(1, |_| UnitCommand {
                    attack: tick == 0 || down && tick % 10 == 0,
                    ..Default::default()
                });
                let state = duel.state(victim);
                if stood && state.health < after_hit {
                    break;
                }
                if state.body.role == "knockdown" {
                    assert_eq!(state.is_safe(), forced || sideways);
                    assert!(state.health < initial);
                    after_hit = state.health;
                }
                if state.body.stance == "down" {
                    down = true;
                    assert!(state.is_safe());
                    assert_eq!(state.health, after_hit);
                    fired |= duel.state(duel.fighter).ammunition["shot"].count < before;
                } else if down {
                    stood = true;
                }
            }
            assert!(
                fired && stood,
                "fired={fired} stood={stood} actions={:?}",
                duel.victim_actions
            );
            assert!(after_hit < initial && duel.state(victim).health < after_hit);
        }
    }
}

/// What a unit does between the hit that throws it and the moment it stands again, asked to go across all along.
struct Recovery {
    role: String,
    /// Angle it turns by, in degrees.
    turn: f32,
    /// Where it goes on the ground.
    slide: Vec2,
}

fn recovery(library: &ContentLibrary, name: &str) -> Recovery {
    const LONGEST_FALL: u32 = 900;
    let falls = |borg: &mut BorgDefinition| {
        borg.resilience.poise = 1.0;
        borg.resilience.balance = 1.0;
    };
    let mut duel = duel(library, [(SHOOTER, &|_| {}), (name, &falls)]);
    let (shooter, victim) = (duel.fighter, duel.victim);
    let mut fallen: Option<(String, Heading, Vec2)> = None;
    for tick in 0..LONGEST_FALL {
        let command = |unit| UnitCommand {
            attack: unit == shooter && tick % 60 == 0 && fallen.is_none(),
            stick: if unit == victim && fallen.is_some() {
                Vec2::X
            } else {
                Vec2::ZERO
            },
            ..UnitCommand::default()
        };
        duel.battle.advance(command).expect("no script fails");
        let state = duel.state(victim);
        if state.body.stance == "down" {
            assert!(state.is_safe(), "{name}: {}", state.body.role);
        }
        let place = Vec2::new(state.position.x, state.position.z);
        match &mut fallen {
            None if state.body.role == "downed" => fallen = Some((String::new(), state.facing, place)),
            Some((role, ..)) if role.is_empty() && state.body.role != "downed" => {
                *role = state.body.role.to_string();
            }
            Some((role, facing, start)) if !role.is_empty() && state.body.role != role.as_str() => {
                return Recovery {
                    role: role.clone(),
                    turn: facing.turn_to(state.facing).abs(),
                    slide: place - *start,
                };
            }
            _ => {}
        }
    }
    panic!("{name} never gets up");
}

#[test]
fn a_fallen_unit_goes_where_it_is_asked_in_its_own_way() {
    const WAYS: [(RollStyle, &str, f32); 5] = [
        (RollStyle::Repeated, "roll", 0.0),
        (RollStyle::Drifting, "drift", 0.0),
        (RollStyle::Turning, "turn_up", 90.0),
        (RollStyle::Facing, "turn_up", 90.0),
        (RollStyle::Reversed, "turn_up", 180.0),
    ];
    /// Borgs of each way that are tried.
    const TRIED: usize = 3;
    for library in libraries() {
        for (style, role, turn) in WAYS {
            let borgs = library.borgs.iter().filter(|(name, borg)| {
                borg.resilience.roll == style
                    && library.with_forms(name).len() == 1
                    && borg.sequences.contains_key("downed_8")
                    && !borg.resilience.withstands.contains("fall")
            });
            for (name, _) in borgs.take(TRIED) {
                let recovery = recovery(library, name.as_str());
                assert_eq!(recovery.role, role, "{name}");
                assert!((recovery.turn - turn).abs() < 2.0, "{name}: {}", recovery.turn);
                if style == RollStyle::Drifting {
                    assert!(recovery.slide.x.abs() > 10.0, "{name}: {}", recovery.slide);
                }
            }
        }
    }
}
