//! The joints that an attack turns or resizes by itself.

use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitState;
use glam::{Vec2, Vec3};

use crate::duel::Duel;
use crate::support::{Spawner, battle, libraries};

/// Distance at which nobody strikes.
const FAR: f32 = 1200.0;
/// Ticks enough for one attack.
const ATTACK_TICKS: u32 = 240;
/// Ticks enough for a blade to appear or to go away.
const BLADE_TICKS: u32 = 10;
/// Slot of the right arm of a gunman.
const ARM: usize = 7;
/// Slot of the head of a borg with legs.
const HEAD: usize = 12;
/// Slots of the blades of a knight that fights on both sides, the one of each side.
const BLADES: [usize; 2] = [20, 21];

fn duel(library: &ContentLibrary, borg: &str, distance: f32) -> Duel {
    Duel::new(library, &borg.parse().expect("a valid name"), distance)
}

fn special() -> UnitCommand {
    UnitCommand {
        special: true,
        ..UnitCommand::default()
    }
}

/// How far a joint is tilted downwards, in degrees.
fn tilt(state: &UnitState, joint: usize) -> f32 {
    state.gun_turns.get(&joint).map_or(0.0, |turn| turn.pitch)
}

fn blades(state: &UnitState) -> [f32; 2] {
    BLADES.map(|slot| {
        state
            .joint_sizes
            .get(&slot)
            .map_or(1.0, |size| size.max_element())
    })
}

/// Presses the special button once and gives what the fighter is at each tick of its attack.
fn after_special(duel: &mut Duel) -> Vec<UnitState> {
    let states = (0..ATTACK_TICKS).map(|tick| {
        duel.run(1, |_| {
            if tick == 0 {
                special()
            } else {
                UnitCommand::default()
            }
        });
        duel.state(duel.fighter).clone()
    });
    states.collect()
}

#[test]
fn a_mortar_aims_when_it_throws_then_comes_back() {
    const MORTAR: usize = 5;
    for library in libraries() {
        let mut duel = duel(library, "pl0c00", FAR);
        let resting = tilt(duel.state(duel.fighter), MORTAR);
        let mut loaded = duel.state(duel.fighter).ammunition["special"].count;
        let states = after_special(&mut duel);
        let thrown = states.iter().find(|state| {
            let is_thrown = state.ammunition["special"].count < loaded;
            loaded = state.ammunition["special"].count;
            is_thrown
        });
        let thrown = tilt(thrown.expect("a throw"), MORTAR);
        assert!((thrown - resting).abs() > 5.0, "{thrown} from {resting}");
        let last = tilt(states.last().expect("a tick"), MORTAR);
        assert!((last - resting).abs() < 1.0, "{last} instead of {resting}");
    }
}

#[test]
fn a_tank_turns_round_for_a_target_that_is_behind() {
    for library in libraries() {
        for (distance, role) in [(FAR, "special"), (-FAR, "special_behind")] {
            let mut duel = duel(library, "pl0c01", distance);
            let states = after_special(&mut duel);
            let started = |state: &UnitState| {
                let mut layers = std::iter::once(&state.body).chain(&state.upper);
                layers.any(|layer| layer.role == role)
            };
            assert!(states.iter().any(started), "{distance}");
            let state = states.last().expect("a tick");
            let target = state.target.expect("a target").point - state.position;
            assert!(state.facing.vector().dot(target) > 0.0, "{distance}");
        }
    }
}

#[test]
fn a_gunman_lowers_its_arm_to_a_target_below() {
    for library in libraries() {
        for borg in [
            "pl0100", "pl0102", "pl0104", "pl0105", "pl0300", "pl0304", "pl0306", "pl0802",
        ] {
            let mut duel = duel(library, borg, FAR / 2.0);
            let mut lowest = 0.0_f32;
            for tick in 0..ATTACK_TICKS {
                duel.run(1, |_| UnitCommand {
                    jump: tick < 24,
                    attack: tick == 24,
                    ..UnitCommand::default()
                });
                lowest = lowest.max(tilt(duel.state(duel.fighter), ARM));
            }
            assert!(lowest > 5.0, "{borg} {lowest}");
            assert_eq!(tilt(duel.state(duel.fighter), ARM), 0.0, "{borg}");
        }
    }
}

#[test]
fn a_knight_puts_its_blades_away_before_it_changes_hands() {
    for library in libraries() {
        let mut duel = duel(library, "pl0205", FAR);
        assert_eq!(blades(duel.state(duel.fighter)), [1.0, 0.0]);
        let states = after_special(&mut duel);
        assert!(states.iter().any(|state| blades(state) == [0.0, 0.0]));
        duel.run(BLADE_TICKS, |_| UnitCommand::default());
        assert_eq!(blades(duel.state(duel.fighter)), [0.0, 1.0]);
    }
}

/// A duel whose victim is on a side of the fighter, the left one for a share of 1.
fn duel_aside(library: &ContentLibrary, borg: &str, side: f32) -> Duel {
    let mut spawner = Spawner::new(library);
    let mut battle = spawner.battle();
    let fighter = spawner.spawn(&mut battle, &borg.parse().expect("a valid name"));
    let mut victim = fighter.clone();
    victim.position += Vec3::X * FAR * side;
    Duel::against(battle, fighter, victim, FAR)
}

fn head_yaw(state: &UnitState) -> f32 {
    state.gun_turns.get(&HEAD).map_or(0.0, |turn| turn.yaw)
}

#[test]
fn a_head_turns_to_a_target_aside_within_its_limits() {
    for library in libraries() {
        for borg in ["pl0000", "pl0208", "pl0400", "pl0615", "pl0b00"] {
            let aim = &library.borgs[&borg.parse().expect("a valid name")].aim;
            let [right, left] = aim.head.as_ref().expect("a head that turns").yaw.turned;
            for side in [-1.0, 1.0] {
                let duel = duel_aside(library, borg, side);
                let yaw = head_yaw(duel.state(duel.fighter));
                assert!(yaw * side > 1.0, "{borg} {side}: {yaw}");
                assert!((right..=left).contains(&yaw), "{borg} {side}: {yaw}");
            }
        }
        let duel = duel_aside(library, "pl0500", 1.0);
        assert_eq!(head_yaw(duel.state(duel.fighter)), 0.0);
    }
}

#[test]
fn a_ninja_holds_its_head_while_it_boosts() {
    const JUMP_HOLD: u32 = 20;
    const RELEASE_TICKS: u32 = 5;
    const BOOST_TICKS: u32 = 30;
    for library in libraries() {
        let mut duel = duel_aside(library, "pl0000", 1.0);
        let boosts = |state: &UnitState| state.body.role == "boost";
        let states: Vec<_> = (0..JUMP_HOLD + RELEASE_TICKS + BOOST_TICKS)
            .map(|tick| {
                let is_boosting = tick >= JUMP_HOLD + RELEASE_TICKS;
                duel.run(1, |_| UnitCommand {
                    jump: tick < JUMP_HOLD || is_boosting,
                    stick: if is_boosting { Vec2::Y } else { Vec2::ZERO },
                    ..UnitCommand::default()
                });
                duel.state(duel.fighter).clone()
            })
            .collect();
        let held = states.iter().filter(|state| boosts(state)).skip(1);
        let held: Vec<_> = held.map(head_yaw).collect();
        assert!(held.len() > 1, "it never boosts");
        assert!(held.iter().all(|yaw| *yaw == held[0] && *yaw != 0.0), "{held:?}");
    }
}

/// The angles a joint has besides its clips.
fn angles(state: &UnitState, joint: usize) -> Vec3 {
    state.joint_angles.get(&joint).copied().unwrap_or_default()
}

#[test]
fn an_arm_bends_while_it_holds_a_beam() {
    const ARM: usize = 7;
    for library in libraries() {
        let states = after_special(&mut duel(library, "pl0208", FAR));
        let is_bent = |state: &UnitState| angles(state, ARM) != Vec3::ZERO;
        assert!(states.iter().any(is_bent));
        assert!(!states.last().is_some_and(is_bent));
    }
}

#[test]
fn a_launcher_shakes_once_its_missile_is_back() {
    const LAUNCHER: usize = 3;
    /// Ticks the next missile takes to be there, so that it is before the first one bursts, which spares nobody.
    const RELOAD_TICKS: u32 = 200;
    let id = "pl0c05".parse().expect("a valid name");
    for library in libraries() {
        let mut borg = library.borgs[&id].clone();
        let missile = borg.ammunition.get_mut("special").expect("a missile");
        missile.reload_ticks = RELOAD_TICKS;
        borg.ammunition_levels.clear();
        let battle = battle(library);
        let fighter = Spawner::new(library).spawn_borg(&battle, &id, borg);
        let mut duel = Duel::between(battle, fighter, FAR);
        let is_still = |state: &UnitState| angles(state, LAUNCHER) == Vec3::ZERO;
        assert!(after_special(&mut duel).iter().all(is_still));
        let shakes = (0..RELOAD_TICKS).any(|_| {
            duel.run(1, |_| UnitCommand::default());
            !is_still(duel.state(duel.fighter))
        });
        assert!(shakes);
    }
}

#[test]
fn bodies_with_wings_float_above_their_place() {
    const BODY: usize = 1;
    for library in libraries() {
        for (borg, height, swing) in [
            ("pl0a00", 24.0, 8.0),
            ("pl0b00", 24.0, 8.0),
            ("pl0205", 10.0, 6.0),
        ] {
            let duel = duel(library, borg, FAR);
            let shift = duel.state(duel.fighter).joint_shifts[&BODY];
            assert!((shift.y - height).abs() <= swing, "{borg} {shift}");
        }
    }
}
