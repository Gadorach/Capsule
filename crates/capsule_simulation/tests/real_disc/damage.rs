//! What the hits cost.

use capsule_simulation::angle::Heading;
use capsule_simulation::input::UnitCommand;
use glam::{Vec2, Vec3Swizzles};

use crate::duel::{Duel, attack_every};
use crate::support::{battle, libraries, spawn};

/// Borgs that strike by themselves from this distance.
const FIGHTERS: [&str; 3] = ["pl0000", "pl0100", "pl0615"];
const DISTANCE: f32 = 200.0;
const LONGEST_ATTACK: u32 = 300;
const ATTACK_PERIOD: u32 = 30;
/// Hit points under which the ones left count.
const COUNTED_HEALTH: f32 = 200.0;

/// The step of a curve for what is left of the hit points.
fn step(left: f32, full: f32, steps: usize) -> usize {
    let left = (left * steps as f32 / full.min(COUNTED_HEALTH)) as usize;
    (steps - left).min(steps - 1)
}

#[test]
fn the_first_hit_costs_what_the_tables_of_the_players_say() {
    for library in libraries() {
        for borg in FIGHTERS {
            let id = borg.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, DISTANCE);
            let rules = &library.rules.first_key_value().expect("rules").1;
            let curves = &rules.damage.players;
            let row = rules.force.handicap;
            let resilience = &library.borgs[&id].resilience;
            let health = duel.state(duel.victim).health;
            let reports = (0..LONGEST_ATTACK).find_map(|tick| {
                duel.run(1, |_| attack_every(ATTACK_PERIOD)(tick));
                let hits = duel.battle.hits();
                (!hits.is_empty()).then(|| hits.to_vec())
            });
            let reports = reports.unwrap_or_else(|| panic!("{borg} hits nothing"));
            let expected: f32 = reports
                .iter()
                .map(|hit| {
                    let given = curves.attack_handicap[row]
                        * curves.attack_health[hit.strike.health_curve][0]
                        * curves.attack_energy[hit.strike.energy_curve][0];
                    let left = health - hit.strike.damage;
                    let courage = &curves.defence_health[resilience.health_curve];
                    let courage = if left > COUNTED_HEALTH {
                        1.0
                    } else {
                        courage[step(left, health, courage.len())]
                    };
                    let taken = curves.defence_handicap[resilience.handicap_curve][row]
                        * curves.defence_energy[resilience.energy_curve][0]
                        * courage;
                    (hit.strike.damage * given * hit.affinity * taken)
                        .floor()
                        .max(1.0)
                })
                .sum();
            assert_eq!(health - duel.state(duel.victim).health, expected, "{borg}");
        }
    }
}

#[test]
fn some_borgs_take_back_half_of_what_their_body_takes() {
    const TICKS: u32 = 1200;
    const HALF: f32 = 0.5;
    const NINJA: &str = "pl0000";
    for library in libraries() {
        for borg in ["pl0702", "pl070a"] {
            let mut battle = battle(library);
            let ninja = spawn(library, &mut battle, &NINJA.parse().expect("a valid name"));
            let samurai = spawn(library, &mut battle, &borg.parse().expect("a valid name"));
            let mut duel = Duel::against(battle, ninja, samurai, DISTANCE);
            let samurai = duel.victim;
            let mut has_regained = false;
            for tick in 0..TICKS {
                let before = duel.state(samurai).health;
                let ninja = duel.state(duel.fighter).position;
                let way = duel.state(samurai).position - ninja;
                // They come back to each other after each throw.
                let command = |unit| UnitCommand {
                    stick: if way.length() > DISTANCE {
                        Vec2::Y
                    } else {
                        Vec2::ZERO
                    },
                    view: Heading::of(if unit == samurai { -way.xz() } else { way.xz() }),
                    ..attack_every(ATTACK_PERIOD)(tick)
                };
                duel.battle.advance(command).expect("no script fails");
                let hits = duel.battle.hits();
                let lost: f32 = hits
                    .iter()
                    .filter(|hit| hit.victim == Some(samurai))
                    .map(|hit| hit.dealt)
                    .sum();
                let regained: f32 = hits
                    .iter()
                    .filter(|hit| hit.attacker == samurai && !hit.is_shot)
                    .map(|hit| (hit.dealt * HALF).floor())
                    .sum();
                let state = duel.state(samurai);
                if state.health <= 0.0 {
                    break;
                }
                let expected = (before - lost + regained).min(state.maximum_health);
                assert_eq!(state.health, expected, "{borg}");
                has_regained |= state.health > before;
            }
            assert!(has_regained, "{borg}");
        }
    }
}

#[test]
fn the_hits_do_not_wear_the_poise_of_some_borgs() {
    const TICKS: u32 = 300;
    const NINJA: &str = "pl0000";
    const STEADY: [&str; 2] = ["pl0602", "pl080a_as_pl080b"];
    for library in libraries() {
        let wears = |borg: &str| {
            let mut battle = battle(library);
            let ninja = spawn(library, &mut battle, &NINJA.parse().expect("a valid name"));
            let victim = spawn(library, &mut battle, &borg.parse().expect("a valid name"));
            let mut duel = Duel::against(battle, ninja, victim, DISTANCE);
            let first = duel.state(duel.victim).clone();
            let is_worn = (0..TICKS).any(|tick| {
                duel.run(1, |_| attack_every(ATTACK_PERIOD)(tick));
                duel.state(duel.victim).poise < first.poise
            });
            assert!(duel.state(duel.victim).health < first.health, "{borg}");
            is_worn
        };
        assert!(wears("pl080a"));
        for borg in STEADY {
            assert!(!wears(borg), "{borg}");
        }
    }
}
