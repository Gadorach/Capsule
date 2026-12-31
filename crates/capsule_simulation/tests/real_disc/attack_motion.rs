//! What the attacks do to the speed of the units, and to the turn of their upper bodies.

use capsule_content::library::ContentLibrary;
use capsule_simulation::angle::Heading;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitState;
use glam::{Vec2, Vec3};

use crate::attack_start::AttackStart;
use crate::duel::Duel;
use crate::support::{WALK_TILT, battle, libraries, spawn};

/// Longer than any attack that is tried lasts.
const LONGEST_ATTACK: u32 = 240;
/// Ticks a unit runs for before it attacks.
const RUN_TICKS: u32 = 30;
/// Degrees by which an upper body turns to its target in a tick.
const TORSO_STEP: f32 = 11.25;
/// Longer than any attack takes to gather.
const CHARGE_TICKS: u32 = 400;
/// Speed under which a unit that slides raises no dust.
const DUST_SPEED: f32 = 3.0;

/// What a unit is at a tick, and how many clouds of dust it has raised.
struct Moment {
    unit: UnitState,
    dusts: usize,
}

/// A borg, and the same one at a place from it, ahead of it along Z.
fn duel(library: &ContentLibrary, borg: &str, away: Vec3) -> Duel {
    let mut battle = battle(library);
    let id = borg.parse().expect("a valid name");
    let fighter = spawn(library, &mut battle, &id);
    let mut victim = fighter.clone();
    victim.position += away.with_z(0.0);
    let mut duel = Duel::against(battle, fighter, victim, away.z);
    duel.load();
    duel
}

/// Attacks once, and gives what the unit is at each tick.
fn attack(duel: &mut Duel, held: impl Fn(&UnitState) -> UnitCommand) -> Vec<Moment> {
    let moments = (0..LONGEST_ATTACK).map(|tick| {
        let command = UnitCommand {
            attack: tick == 0,
            ..held(duel.state(duel.fighter))
        };
        duel.run(1, |_| command);
        let effects = duel.battle.effects().iter();
        Moment {
            unit: duel.state(duel.fighter).clone(),
            dusts: effects
                .filter(|effect| effect.id.as_str() == "slide_dust")
                .count(),
        }
    });
    moments.collect()
}

fn attack_from(library: &ContentLibrary, borg: &str, away: Vec3, start: AttackStart) -> Vec<Moment> {
    let mut duel = duel(library, borg, away);
    start.reach(&mut duel);
    attack(&mut duel, |_| UnitCommand::default())
}

/// A stick held to the side of the target.
fn aside(unit: &UnitState) -> UnitCommand {
    let to_target = unit.target.expect("a target").point - unit.position;
    UnitCommand {
        stick: Vec2::X * WALK_TILT,
        view: Heading::of(Vec2::new(to_target.x, to_target.z)),
        ..UnitCommand::default()
    }
}

/// The turns of an upper body that shoots aside while its unit runs, then the ones it has after its shot.
fn turns_aside(library: &ContentLibrary, borg: &str) -> (Vec<f32>, Vec<f32>) {
    let mut duel = duel(library, borg, Vec3::Z * 1600.0);
    for _ in 0..RUN_TICKS {
        let command = aside(duel.state(duel.fighter));
        duel.run(1, |_| command);
    }
    let units = attack(&mut duel, aside).into_iter().map(|moment| moment.unit);
    let (shooting, over): (Vec<_>, Vec<_>) = units.partition(|unit| unit.upper.is_some());
    let turns = |units: Vec<UnitState>| units.iter().map(|unit| unit.torso_turn).collect();
    (turns(shooting), turns(over))
}

#[test]
fn a_girl_who_slides_stops_as_soon_as_her_clip_moves_her() {
    for library in libraries() {
        let moments = attack_from(library, "pl0300", Vec3::Z * 400.0, AttackStart::Landing);
        let moved = moments
            .iter()
            .position(|moment| moment.unit.body.animation.moves_unit);
        let moved = moved.expect("a clip that moves her");
        let speeds: Vec<_> = moments[..=moved].iter().map(|moment| moment.unit.speed).collect();
        assert!(speeds[moved - 1] > 0.0, "{speeds:?}");
        assert_eq!(speeds[moved], 0.0, "{speeds:?}");
    }
}

#[test]
fn a_unit_that_slides_raises_dust_as_long_as_it_is_fast() {
    for library in libraries() {
        let moments = attack_from(library, "pl0300", Vec3::Z * 400.0, AttackStart::Landing);
        let raised = moments.windows(2).filter(|pair| pair[1].dusts > pair[0].dusts);
        let speeds: Vec<_> = raised.map(|pair| pair[1].unit.speed).collect();
        assert!(!speeds.is_empty());
        assert!(speeds.iter().all(|&speed| speed > DUST_SPEED), "{speeds:?}");
    }
}

#[test]
fn a_bounce_slows_down_from_its_first_tick() {
    for library in libraries() {
        for borg in ["pl0600", "pl0615"] {
            let moments = attack_from(library, borg, Vec3::Z * 500.0, AttackStart::Airborne);
            // It still climbs as it did when the attack starts.
            let climbs: Vec<_> = moments
                .iter()
                .map(|moment| moment.unit.vertical_speed)
                .skip_while(|&climb| climb > 0.0)
                .skip_while(|&climb| climb <= 0.0)
                .take_while(|&climb| climb > 0.0)
                .collect();
            assert!(climbs.len() > 2, "{borg}: {climbs:?}");
            assert!((climbs[0] - 28.8).abs() < 0.01, "{borg}: {climbs:?}");
            assert!(climbs.is_sorted_by(|one, next| one > next), "{borg}: {climbs:?}");
        }
    }
}

#[test]
fn a_flight_goes_on_for_one_more_tick_once_it_has_touched_its_target() {
    for library in libraries() {
        let moments = attack_from(library, "pl0407", Vec3::Z * 500.0, AttackStart::Airborne);
        let leaning = moments.iter().position(|moment| moment.unit.touches_target);
        let leaning = leaning.expect("a target in the way");
        // Nothing pulls the unit down until its flight ends.
        let pulls = moments[leaning..].iter().map(|moment| moment.unit.gravity);
        let pulls: Vec<_> = pulls.take(3).collect();
        assert_eq!(pulls[..2], [0.0, 0.0], "{pulls:?}");
        assert!(pulls[2] < 0.0, "{pulls:?}");
    }
}

#[test]
fn a_unit_is_not_sent_back_by_what_it_hits_as_its_flight_ends() {
    for library in libraries() {
        let moments = attack_from(library, "pl0404", Vec3::Z * 500.0, AttackStart::Airborne);
        let attacks = moments.iter().map(|moment| &moment.unit);
        let attacks: Vec<_> = attacks
            .take_while(|unit| unit.body.role == "near_in_air")
            .collect();
        let leaning = attacks.iter().position(|unit| unit.touches_target);
        let hits = attacks.iter().position(|unit| unit.has_just_touched());
        assert!(leaning < hits, "{leaning:?}, {hits:?}");
        let turns = attacks
            .iter()
            .map(|unit| unit.heading.degrees() - unit.facing.degrees());
        let turns: Vec<_> = turns.collect();
        assert!(turns.iter().all(|turn| turn.abs() < 90.0), "{turns:?}");
    }
}

#[test]
fn a_unit_that_its_strike_throws_back_leaves_while_the_hit_still_holds_it() {
    const NURSE: &str = "pl0900";
    const THROW_SPEED: f32 = 8.0;
    for library in libraries() {
        let mut duel = duel(library, NURSE, Vec3::Z * 600.0);
        let states: Vec<_> = (0..LONGEST_ATTACK)
            .map(|tick| {
                duel.run(1, |_| UnitCommand {
                    special: tick == 0,
                    ..UnitCommand::default()
                });
                duel.state(duel.fighter).clone()
            })
            .collect();
        let held: Vec<_> = states.iter().filter(|state| state.freeze_ticks > 0).collect();
        assert!(held.len() > 5, "{}", held.len());
        let climbs = held.windows(2).skip(1);
        assert!(climbs.clone().all(|pair| pair[1].position.y > pair[0].position.y));
        assert!(climbs.skip(1).all(|pair| pair[1].position.z < pair[0].position.z));
        // The whole speed of the throw goes along the ground in the fall that follows.
        let fall = states
            .iter()
            .skip_while(|state| state.freeze_ticks == 0)
            .find(|state| state.body.action == "fall" && state.body.ticks > 1)
            .expect("a unit that falls");
        assert!((fall.speed - THROW_SPEED).abs() < 0.2, "{}", fall.speed);
    }
}

#[test]
fn a_dragon_slows_down_as_much_while_its_hit_holds_it() {
    const KEPT: f32 = 0.95;
    for library in libraries() {
        for borg in ["pl0800", "pl0801"] {
            let moments = attack_from(library, borg, Vec3::Z * 300.0, AttackStart::Standing);
            let held = moments
                .iter()
                .skip_while(|moment| moment.unit.freeze_ticks == 0)
                .take_while(|moment| moment.unit.freeze_ticks > 0);
            let speeds: Vec<_> = held.map(|moment| moment.unit.speed).collect();
            assert!(speeds.len() > 2, "{borg}: {speeds:?}");
            let slows = |pair: &[f32]| pair[1] <= pair[0] * KEPT + 0.001;
            assert!(speeds.windows(2).all(slows), "{borg}: {speeds:?}");
        }
    }
}

#[test]
fn an_upper_body_turns_to_a_target_aside_step_by_step() {
    for library in libraries() {
        let away = Vec3::new(1200.0, 0.0, 200.0);
        let moments = attack_from(library, "pl0504", away, AttackStart::Standing);
        let turns: Vec<_> = moments.iter().map(|moment| moment.unit.torso_turn).collect();
        let steps: Vec<_> = (0..=4).map(|step| step as f32 * TORSO_STEP).collect();
        assert_eq!(turns[..steps.len()], steps[..]);
        assert_eq!(turns[steps.len()], steps[steps.len() - 1], "{turns:?}");
    }
}

#[test]
fn an_upper_body_faces_ahead_again_the_tick_after_a_shot_unless_its_borg_keeps_the_turn() {
    for library in libraries() {
        for (borg, keeps) in [("pl0000", false), ("pl0001", true)] {
            let (shooting, over) = turns_aside(library, borg);
            let last = shooting[shooting.len() - 1];
            assert!(last.abs() > TORSO_STEP, "{borg}: {shooting:?}");
            let kept = if keeps { last } else { 0.0 };
            assert_eq!(over[0], kept, "{borg}: {over:?}");
        }
    }
}

#[test]
fn a_blue_machine_that_strikes_out_of_a_step_rests_on_its_target_until_it_hits_it() {
    for library in libraries() {
        for borg in ["pl0601", "pl0609", "pl0617", "pl061d"] {
            let moments = attack_from(library, borg, Vec3::Z * 500.0, AttackStart::Stepping);
            let until_hit = moments.iter().map(|moment| &moment.unit);
            let until_hit: Vec<_> = until_hit.take_while(|unit| !unit.has_just_touched()).collect();
            assert!(until_hit.len() < moments.len(), "{borg} hits nothing");
            assert!(
                until_hit.iter().all(|unit| unit.body.role == "near_in_step"),
                "{borg}"
            );
            let moved = until_hit.iter().map(|unit| unit.body.animation.moves_unit);
            let moved: Vec<_> = moved.collect();
            assert!(moved.contains(&true), "{borg}");
            // It leaves its clip the moment it leans on its target.
            let leaning = until_hit.iter().rposition(|unit| unit.touches_target);
            let leaning = leaning.expect("a target in the way");
            assert!(!moved[leaning], "{borg}: {moved:?}");
        }
    }
}

#[test]
fn a_unit_floats_until_the_end_of_its_beam() {
    let shot = UnitCommand {
        attack: true,
        ..UnitCommand::default()
    };
    let special = UnitCommand {
        special: true,
        ..UnitCommand::default()
    };
    let beams = [
        ("pl0615", "shot_charged", shot),
        ("pl0629", "shot_charged", shot),
        ("pl062a", "special_charged", special),
    ];
    for library in libraries() {
        for (borg, role, gathering) in beams {
            let mut duel = duel(library, borg, Vec3::Z * 1600.0);
            duel.run(CHARGE_TICKS, |_| gathering);
            let units = (0..LONGEST_ATTACK).map(|_| {
                duel.run(1, |_| UnitCommand::default());
                let unit = duel.state(duel.fighter);
                (unit.body.role.to_string(), unit.vertical_speed)
            });
            let climbs: Vec<_> = units
                .skip_while(|(played, _)| played != role)
                .take_while(|(played, _)| played == role)
                .map(|(_, climb)| climb)
                .collect();
            let first = climbs.iter().position(|&climb| climb > 0.0);
            let first = first.unwrap_or_else(|| panic!("{borg}: {climbs:?}"));
            let floating = &climbs[first..];
            assert!(floating.len() > 80, "{borg}: {climbs:?}");
            assert!(floating.iter().all(|&climb| climb == 4.0), "{borg}: {climbs:?}");
        }
    }
}
