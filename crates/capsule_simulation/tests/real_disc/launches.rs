//! What the borgs launch in the middle of their attacks leaves when their sequence says so, and does what it must.

use std::collections::{BTreeMap, BTreeSet};

use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Projectile;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitPose;
use glam::Vec2;

use crate::attack_start::AttackStart;
use crate::duel::Duel;
use crate::side_step::push;
use crate::support::{WALK_TILT, libraries};

/// Distance the shots leave from.
const FAR: f32 = 1500.0;
/// Far enough for the balls to stop before their target.
const OUT_OF_REACH: f32 = 2500.0;
/// Distance the strikes start from.
const NEAR: f32 = 300.0;
/// Time that is enough to charge any attack.
const CHARGE_TICKS: u32 = 400;
/// What the names of the borgs that turn into something else hold.
const TURNED: &str = "_as_";
/// Longer than anything that is launched lasts.
const LONGEST_TICKS: u32 = 700;
/// Time the shortest ray needs to grow and to shrink.
const SHORT_RAY_TICKS: usize = 25;
/// Long enough for a heavy unit to make several steps.
const WALK_TICKS: usize = 600;
/// Tick at which a unit that is pushed is in its quick step.
const STEP_TICK: u32 = 10;
/// Ticks between two presses that keep a series of strikes going.
const PRESS_PERIOD: u32 = 6;
/// Longer than a series of strikes lasts.
const STRIKES_TICKS: u32 = 300;
/// How many balls that slow down a unit can have at once.
const MOST_BALLS: usize = 4;
/// Ticks between two charges, while the unit stands.
const REST_TICKS: u32 = 100;
/// Ticks a ball is there when a volley goes through it at the start of each charge.
const BALL_TICKS: usize = 606;

/// An attack, and the most things with some names there are at once after it.
struct Launch {
    borg: &'static str,
    distance: f32,
    start: AttackStart,
    /// How long the button of the attack is held.
    held: u32,
    counts: &'static [(&'static str, usize)],
}

const LAUNCHES: &[Launch] = &[
    Launch {
        borg: "pl0006",
        distance: NEAR,
        start: AttackStart::Standing,
        held: 1,
        counts: &[("first_flames", 1), ("swelling_part_2", 25)],
    },
    Launch {
        borg: "pl0700",
        distance: FAR,
        start: AttackStart::Standing,
        held: 1,
        counts: &[("shot", 1)],
    },
    Launch {
        borg: "pl0703",
        distance: FAR,
        start: AttackStart::Standing,
        held: 1,
        counts: &[("shot", 1)],
    },
    Launch {
        borg: "pl070d",
        distance: FAR,
        start: AttackStart::Standing,
        held: 1,
        counts: &[("shot", 1), ("shot_with_1", 1), ("shot_with_2", 1)],
    },
    Launch {
        borg: "pl070b",
        distance: FAR,
        start: AttackStart::Standing,
        held: 1,
        counts: &[("shot", 1), ("shot_with_2", 1)],
    },
    Launch {
        borg: "pl0a01",
        distance: FAR,
        start: AttackStart::Standing,
        held: CHARGE_TICKS,
        counts: &[("shot_charged", 1)],
    },
    Launch {
        borg: "pl0a02",
        distance: FAR,
        start: AttackStart::Standing,
        held: 1,
        counts: &[("shot", 1)],
    },
    Launch {
        borg: "pl0a03",
        distance: FAR,
        start: AttackStart::Standing,
        held: CHARGE_TICKS,
        counts: &[("shot_charged", 1)],
    },
    Launch {
        borg: "pl0a06",
        distance: FAR,
        start: AttackStart::Standing,
        held: CHARGE_TICKS,
        counts: &[("shot_charged", 1)],
    },
    Launch {
        borg: "pl0a07",
        distance: FAR,
        start: AttackStart::Standing,
        held: 1,
        counts: &[("blade", 1)],
    },
    Launch {
        borg: "pl0a07",
        distance: NEAR,
        start: AttackStart::Standing,
        held: 1,
        counts: &[("blade", 1)],
    },
    Launch {
        borg: "pl0a08",
        distance: FAR,
        start: AttackStart::Standing,
        held: CHARGE_TICKS,
        counts: &[("shot_charged", 1)],
    },
    Launch {
        borg: "pl0a04",
        distance: FAR,
        start: AttackStart::Standing,
        held: 1,
        counts: &[("shot", 1)],
    },
    Launch {
        borg: "pl0a04",
        distance: FAR,
        start: AttackStart::Standing,
        held: CHARGE_TICKS,
        counts: &[("shot_charged", 1), ("explosion_12", 1)],
    },
    Launch {
        borg: "pl0a08",
        distance: FAR,
        start: AttackStart::Standing,
        held: 1,
        counts: &[("shot", 1)],
    },
    Launch {
        borg: "pl0a09",
        distance: FAR,
        start: AttackStart::Standing,
        held: 1,
        counts: &[("shot", 1)],
    },
    Launch {
        borg: "pl0a09",
        distance: FAR,
        start: AttackStart::Standing,
        held: CHARGE_TICKS,
        counts: &[("shot_charged", 1), ("explosion_12", 1)],
    },
    Launch {
        borg: "pl0b02",
        distance: FAR,
        start: AttackStart::Standing,
        held: CHARGE_TICKS,
        counts: &[("shot_charged", 1), ("tornado_end_0", 1)],
    },
    Launch {
        borg: "pl0b04",
        distance: FAR,
        start: AttackStart::Standing,
        held: 1,
        counts: &[
            ("shot", 1),
            ("shot_with_1", 1),
            ("shot_with_2", 1),
            ("shot_with_3", 1),
            ("shot_with_4", 1),
        ],
    },
    Launch {
        borg: "pl0b04",
        distance: FAR,
        start: AttackStart::Standing,
        held: CHARGE_TICKS,
        counts: &[("circling_ring_0", 8), ("ring_end_0", 1)],
    },
];

fn duel(library: &ContentLibrary, borg: &str, distance: f32) -> Duel {
    Duel::new(library, &borg.parse().expect("a valid name"), distance)
}

/// Holds the button of the attack for some ticks, then waits, and gives what flies in each tick after it.
fn launch(duel: &mut Duel, held: u32) -> Vec<Vec<Projectile>> {
    let attack = UnitCommand {
        attack: true,
        ..UnitCommand::default()
    };
    press(duel, held, attack)
}

/// The same with the button of the special attack.
fn launch_special(duel: &mut Duel, held: u32) -> Vec<Vec<Projectile>> {
    let special = UnitCommand {
        special: true,
        ..UnitCommand::default()
    };
    press(duel, held, special)
}

/// Gives a command for some ticks, then waits, and gives what flies in each tick after it.
fn press(duel: &mut Duel, held: u32, command: UnitCommand) -> Vec<Vec<Projectile>> {
    duel.run(held, |_| command);
    let mut ticks = Vec::new();
    for _ in 0..LONGEST_TICKS {
        duel.run(1, |_| UnitCommand::default());
        ticks.push(duel.battle.projectiles().to_vec());
    }
    ticks
}

/// Strikes again and again, from a quick step if it takes one, and gives what there is in each tick.
fn strike(duel: &mut Duel, steps: bool) -> Vec<Vec<Projectile>> {
    let tick = |tick: u32| {
        let direction = if steps && tick <= STEP_TICK {
            push(Vec2::Y)
        } else {
            UnitCommand::default()
        };
        let command = UnitCommand {
            attack: tick >= STEP_TICK && (tick - STEP_TICK).is_multiple_of(PRESS_PERIOD),
            ..direction
        };
        duel.run(1, |_| command);
        duel.battle.projectiles().to_vec()
    };
    (0..STRIKES_TICKS).map(tick).collect()
}

/// The most things with each name there are at once.
fn most(ticks: &[Vec<Projectile>]) -> BTreeMap<String, usize> {
    let mut most = BTreeMap::new();
    for things in ticks {
        let mut counts = BTreeMap::<_, usize>::new();
        for thing in things {
            *counts.entry(thing.name.to_string()).or_default() += 1;
        }
        for (name, count) in counts {
            let known = most.entry(name).or_default();
            *known = count.max(*known);
        }
    }
    most
}

/// The first tick something with a name is there in.
fn first(ticks: &[Vec<Projectile>], name: &str) -> Option<usize> {
    let has_it = |things: &Vec<Projectile>| things.iter().any(|thing| thing.name == name);
    ticks.iter().position(has_it)
}

#[test]
fn each_attack_launches_what_its_sequence_says() {
    for library in libraries() {
        for attack in LAUNCHES {
            let mut duel = duel(library, attack.borg, attack.distance);
            attack.start.reach(&mut duel);
            let ticks = launch(&mut duel, attack.held);
            let most = most(&ticks);
            for (name, count) in attack.counts {
                assert!(
                    most.get(*name) >= Some(count),
                    "{}, {name}: {most:?}",
                    attack.borg
                );
            }
        }
    }
}

#[test]
fn the_sword_of_the_other_hand_leaves_fire_behind_it() {
    for library in libraries() {
        let mut duel = duel(library, "pl0205", NEAR);
        // Its special attack makes it change hands.
        launch_special(&mut duel, 1);
        let most = most(&launch(&mut duel, 1));
        assert_eq!(most.get("fire"), Some(&1), "{most:?}");
        assert!(most.get("ring_flame_0") > Some(&1), "{most:?}");
    }
}

#[test]
fn a_blade_that_leaves_comes_back_to_the_hand() {
    for library in libraries() {
        let mut duel = duel(library, "pl0a08", FAR);
        let held = |duel: &Duel| {
            let UnitPose { held_parts, .. } = duel.battle.unit(duel.fighter).expect("a unit").pose();
            held_parts.len()
        };
        let whole = held(&duel);
        duel.run(CHARGE_TICKS, |_| UnitCommand {
            attack: true,
            ..UnitCommand::default()
        });
        let mut counts = Vec::new();
        for _ in 0..LONGEST_TICKS {
            duel.run(1, |_| UnitCommand::default());
            let is_away = !duel.battle.projectiles().is_empty();
            counts.push((is_away, held(&duel)));
        }
        counts.dedup();
        assert_eq!(counts, [(false, whole), (true, whole - 1), (false, whole)]);
    }
}

#[test]
fn the_two_blades_that_float_around_their_unit_leave_and_come_back() {
    // Both blades show the same part of the model, which counts once.
    // Those of the first one have a disc that leaves with them.
    for (borg, parts) in [("pl0701", 2), ("pl070c", 1)] {
        for library in libraries() {
            let mut duel = duel(library, borg, FAR);
            let there = |duel: &Duel| {
                let UnitPose { held_parts, .. } = duel.battle.unit(duel.fighter).expect("a unit").pose();
                let ammunition = &duel.state(duel.fighter).ammunition["shot"];
                (held_parts.len(), ammunition.count)
            };
            let (whole, shots) = there(&duel);
            duel.run(1, |_| UnitCommand {
                attack: true,
                ..UnitCommand::default()
            });
            let mut moments = Vec::new();
            for _ in 0..LONGEST_TICKS {
                duel.run(1, |_| UnitCommand::default());
                moments.push((duel.battle.projectiles().len(), there(&duel)));
            }
            let away = moments.iter().filter(|(blades, _)| *blades == 2);
            let (kept, left) = away.map(|(_, there)| *there).min().expect("two blades");
            assert_eq!((kept, left), (whole - parts, shots - 1), "{borg}");
            assert_eq!(moments.last(), Some(&(0, (whole, shots))), "{borg}");
        }
    }
}

#[test]
fn a_blade_that_floats_sparkles_wherever_it_is() {
    for library in libraries() {
        let mut duel = duel(library, "pl0701", FAR);
        let sparks = |duel: &Duel| -> BTreeSet<String> {
            let effects = duel.battle.effects().iter();
            let own = effects.filter(|effect| effect.maker == duel.fighter);
            let names = own.map(|effect| effect.id.to_string());
            names.filter(|name| name.ends_with("blade_spark")).collect()
        };
        let floating = ["blade_spark", "second_blade_spark"].map(str::to_owned);
        assert_eq!(sparks(&duel), floating.clone().into());
        duel.run(1, |_| UnitCommand {
            attack: true,
            ..UnitCommand::default()
        });
        let mut flying = Vec::new();
        for _ in 0..LONGEST_TICKS {
            duel.run(1, |_| UnitCommand::default());
            if !duel.battle.projectiles().is_empty() {
                flying.push(sparks(&duel));
            }
        }
        // The sparks of the second blade are those of any other one once it has left its unit.
        let own = BTreeSet::from([floating[0].clone()]);
        assert!(flying.contains(&own), "{flying:?}");
        assert!(flying.iter().all(|sparks| !sparks.is_empty()));
    }
}

#[test]
fn a_ball_rolls_to_its_target_and_strikes_it() {
    for library in libraries() {
        let mut duel = duel(library, "pl0a02", FAR);
        let health = duel.state(duel.victim).health;
        let ticks = launch(&mut duel, 1);
        assert!(duel.state(duel.victim).health < health, "{:?}", most(&ticks));
        assert!(ticks.last().is_some_and(Vec::is_empty));
    }
}

#[test]
fn a_ball_that_slows_down_takes_the_place_of_the_oldest_one() {
    for library in libraries() {
        let mut duel = duel(library, "pl0a01", OUT_OF_REACH);
        let mut most = 0;
        for _ in 0..=MOST_BALLS {
            let charges = UnitCommand {
                attack: true,
                ..UnitCommand::default()
            };
            most = most.max(most_balls(&mut duel, CHARGE_TICKS, charges));
            // Its next shots leave from beside the balls: each one that goes through a ball wears it out.
            let walks = UnitCommand {
                stick: Vec2::X,
                ..UnitCommand::default()
            };
            most = most.max(most_balls(&mut duel, CHARGE_TICKS / 2, walks));
        }
        assert_eq!(most, MOST_BALLS);
    }
}

#[test]
fn a_ball_that_has_stopped_goes_once_enough_shots_have_gone_through_it() {
    for library in libraries() {
        let mut duel = duel(library, "pl0a01", OUT_OF_REACH);
        // Each charge starts with a volley, which the ball stands in the way of.
        let mut counts = Vec::new();
        for tick in 0..CHARGE_TICKS * 3 {
            let phase = tick % (CHARGE_TICKS + REST_TICKS);
            duel.run(1, |_| UnitCommand {
                attack: phase < CHARGE_TICKS,
                ..UnitCommand::default()
            });
            counts.push(balls(&duel));
        }
        let first = counts.iter().position(|&count| count == 1);
        let first = first.expect("a ball");
        let gone = counts[first..]
            .windows(2)
            .position(|counts| counts[1] < counts[0]);
        let standing = gone.expect("a ball that goes");
        assert!(standing.abs_diff(BALL_TICKS) <= 2, "{standing}");
    }
}

/// How many balls there are.
fn balls(duel: &Duel) -> usize {
    let shots = duel.battle.projectiles().iter();
    shots.filter(|shot| shot.name == "shot_charged").count()
}

/// The most balls there are at once while the unit does something.
fn most_balls(duel: &mut Duel, ticks: u32, command: UnitCommand) -> usize {
    let counts = (0..ticks).map(|_| {
        duel.run(1, |_| command);
        balls(duel)
    });
    counts.max().unwrap_or_default()
}

#[test]
fn a_light_gathers_before_a_great_ray_that_strikes_from_afar() {
    for library in libraries() {
        let mut duel = duel(library, "pl0704", FAR);
        let health = duel.state(duel.victim).health;
        let ticks = launch_special(&mut duel, CHARGE_TICKS);
        let light = first(&ticks, "gathering_light");
        let ray = first(&ticks, "special_charged");
        assert!(light.is_some() && light < ray, "{light:?} {ray:?}");
        assert!(duel.state(duel.victim).health < health);
        assert!(ticks.last().is_some_and(Vec::is_empty), "{:?}", most(&ticks));
    }
}

#[test]
fn a_ray_lasts_until_its_unit_lets_it_go() {
    let charged = |borg, name| (borg, CHARGE_TICKS, false, name);
    let special = |borg, held, name| (borg, held, true, name);
    let rays = [
        charged("pl0615", "shot_charged"),
        charged("pl0629", "shot_charged"),
        special("pl061a", 1, "special"),
        special("pl062a", CHARGE_TICKS, "special_charged"),
        special("pl0802_as_pl0803", 1, "special"),
        special("pl0808", CHARGE_TICKS, "special_charged"),
        special("pl080a_as_pl080b", 1, "great_ray"),
    ];
    for library in libraries() {
        for (borg, held, is_special, name) in rays {
            let mut duel = duel(library, borg, FAR);
            // Some borgs only shoot once they have turned into something else.
            if borg.contains(TURNED) {
                duel.load();
                launch_special(&mut duel, 1);
            }
            let health = duel.state(duel.victim).health;
            let ticks = if is_special {
                launch_special(&mut duel, held)
            } else {
                launch(&mut duel, held)
            };
            let lasted = ticks.iter().flatten().filter(|thing| thing.name == name).count();
            assert!(
                lasted > SHORT_RAY_TICKS,
                "{borg}: {lasted} ticks, {:?}",
                most(&ticks)
            );
            assert!(duel.state(duel.victim).health < health, "{borg}");
            assert!(
                ticks.last().is_some_and(Vec::is_empty),
                "{borg}: {:?}",
                most(&ticks)
            );
        }
    }
}

#[test]
fn the_ground_bursts_where_a_strike_hits_it() {
    for library in libraries() {
        let strikes = [
            ("pl0602", true, "ground_blow"),
            ("pl080a_as_pl080b", false, "ground_wave"),
        ];
        for (borg, steps, name) in strikes {
            let ticks = strike(&mut duel(library, borg, NEAR), steps);
            assert!(first(&ticks, name).is_some(), "{borg}: {:?}", most(&ticks));
        }
    }
}

#[test]
fn ring_flames_keep_their_random_positions_and_fade_ticks() {
    for library in libraries() {
        let [mut reference, mut native] = Duel::scripted_and_native(library, &"pl0515".parse().unwrap(), FAR);
        let mut fading = false;
        for tick in 0..240 {
            let command = |_| push(Vec2::X * WALK_TILT);
            reference.run(1, command);
            native.run(1, command);
            assert_eq!(reference.battle.digest(), native.battle.digest(), "tick {tick}");
            let expected = reference.battle.projectiles();
            let actual = native.battle.projectiles();
            assert_eq!(expected.len(), actual.len());
            for (a, b) in expected.iter().zip(actual) {
                if a.name.starts_with("ring_flame") {
                    assert_eq!(a.placement_between(0.5), b.placement_between(0.5));
                    assert_eq!(a.opacity(0.5), b.opacity(0.5));
                    fading |= a.opacity(0.5) > 0. && a.opacity(0.5) < 1.;
                }
            }
        }
        assert!(fading);
    }
}

#[test]
fn a_dragon_that_walks_stamps_a_ring_out_of_the_ground_at_each_of_its_steps() {
    for library in libraries() {
        let mut duel = duel(library, "pl0500", FAR);
        let mut counts = Vec::new();
        for _ in 0..WALK_TICKS {
            duel.run(1, |_| push(Vec2::X * WALK_TILT));
            let things = duel.battle.projectiles().iter();
            counts.push(things.filter(|thing| thing.name == "foot_ring").count());
        }
        let stamps = counts
            .windows(2)
            .enumerate()
            .filter(|(_, pair)| pair[1] > pair[0]);
        let stamps: Vec<_> = stamps.map(|(tick, _)| tick).collect();
        assert!(stamps.len() > 2, "{stamps:?}");
        assert!(stamps[stamps.len() - 1] > WALK_TICKS / 2, "{stamps:?}");
    }
}
