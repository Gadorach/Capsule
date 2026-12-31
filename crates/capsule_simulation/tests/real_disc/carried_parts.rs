//! What the borgs carry, wear and take with them, and what they do with it.

use std::collections::BTreeSet;

use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::{PartChange, UnitState};
use glam::{Vec2, Vec3};

use crate::duel::{Duel, attack_every};
use crate::support::libraries;

/// Distance at which nobody strikes.
const FAR: f32 = 1200.0;
/// Distance at which a borg strikes.
const NEAR: f32 = 150.0;
/// Ticks enough for one attack.
const ATTACK_TICKS: u32 = 240;
/// Ticks enough for a rider to shoot all it has and to have it again.
const RELOAD_TICKS: u32 = 1500;
/// Slots of the hands.
const HANDS: [usize; 2] = [7, 11];

pub fn duel(library: &ContentLibrary, borg: &str) -> Duel {
    Duel::new(library, &borg.parse().expect("a valid name"), FAR)
}

/// Two borgs close enough to strike.
pub fn close_duel(library: &ContentLibrary, borg: &str) -> Duel {
    let borg = borg.parse().expect("a valid name");
    Duel::new(library, &borg, library.borgs[&borg].ranges.near / 2.0)
}

pub fn change(state: &UnitState, part: &str) -> PartChange {
    state.part_changes.get(part).copied().unwrap_or_default()
}

pub fn size(state: &UnitState, part: &str) -> f32 {
    change(state, part).size.map_or(1.0, |size| size.max_element())
}

/// Gives what the fighter is at each tick once it has been asked something in the first one.
pub fn states_after(duel: &mut Duel, command: UnitCommand) -> Vec<UnitState> {
    let states = (0..ATTACK_TICKS).map(|tick| {
        duel.run(1, |_| {
            if tick == 0 {
                command
            } else {
                UnitCommand::default()
            }
        });
        duel.state(duel.fighter).clone()
    });
    states.collect()
}

pub fn attack() -> UnitCommand {
    UnitCommand {
        attack: true,
        ..UnitCommand::default()
    }
}

pub fn special() -> UnitCommand {
    UnitCommand {
        special: true,
        ..UnitCommand::default()
    }
}

#[test]
fn a_gunman_takes_a_gun_in_its_hand_to_shoot() {
    for library in libraries() {
        for borg in ["pl0100", "pl0101", "pl0108"] {
            let mut duel = duel(library, borg);
            let is_drawn = |state: &UnitState| {
                let guns = ["gun", "second_gun"].map(|gun| change(state, gun).joint);
                guns.into_iter().flatten().any(|joint| HANDS.contains(&joint))
            };
            duel.run(1, |_| UnitCommand::default());
            assert!(!is_drawn(duel.state(duel.fighter)), "{borg}");
            let states = states_after(&mut duel, attack());
            assert!(states.iter().any(is_drawn), "{borg}");
        }
    }
}

#[test]
fn barrels_turn_while_the_gun_shoots_then_stop() {
    for library in libraries() {
        let mut duel = duel(library, "pl0102");
        let states = states_after(&mut duel, attack());
        let angles = states.iter().map(|state| change(state, "barrels").rotation);
        let angles: Vec<_> = angles.map(|angles| angles.expect("an angle").x).collect();
        let is_turning = |angles: &[f32]| angles[0] != angles[1];
        assert!(is_turning(&angles[10..12]), "{angles:?}");
        assert!(!is_turning(&angles[angles.len() - 2..]), "{angles:?}");
    }
}

#[test]
fn a_cannon_falls_in_the_place_of_the_rifle() {
    for library in libraries() {
        let mut duel = duel(library, "pl0104");
        duel.run(ATTACK_TICKS, |_| UnitCommand::default());
        let state = duel.state(duel.fighter);
        assert!((size(state, "rifle") - 1.0).abs() < 0.01);
        assert_eq!(size(state, "cannon"), 0.0);
        let states = states_after(&mut duel, special());
        let height = |state: &UnitState| change(state, "cannon").translation.expect("a place").y;
        let shown = states.iter().filter(|state| size(state, "cannon") > 0.0);
        let heights: Vec<_> = shown.map(height).collect();
        let highest = heights.iter().copied().fold(f32::MIN, f32::max);
        let lowest = heights.iter().copied().fold(f32::MAX, f32::min);
        assert!(highest - lowest > 100.0, "{heights:?}");
        assert!(
            states
                .iter()
                .all(|state| size(state, "rifle") == 0.0 || size(state, "cannon") == 0.0)
        );
    }
}

#[test]
fn a_robot_king_turns_its_blade_as_it_strikes_and_the_blade_leaves_a_trail() {
    /// Angle its first strike turns the blade by, and the one the end of this strike brings it to.
    const TURNS: [f32; 2] = [180.0, 360.0];
    let turned = |state: &UnitState| {
        let rotation = change(state, "second_weapon").rotation;
        rotation.map_or(0.0, |rotation| rotation.y)
    };
    let leaves_trail = |state: &UnitState| {
        let mut trails = state.body.trails.iter();
        trails.any(|(name, _)| name == "second_weapon_trail_44")
    };
    for library in libraries() {
        for borg in ["pl0610", "pl061e", "pl0621", "pl0623"] {
            let states = states_after(&mut close_duel(library, borg), attack());
            let angles: Vec<_> = states.iter().map(turned).collect();
            for turn in TURNS {
                assert!(
                    angles.iter().any(|angle| (angle - turn).abs() < 0.1),
                    "{borg} {angles:?}"
                );
            }
            let trail = states.iter().filter(|state| leaves_trail(state)).count();
            assert!((1..states.len()).contains(&trail), "{borg} {trail}");
            assert!(!leaves_trail(states.last().expect("a state")), "{borg}");
        }
    }
}

/// Gives a number of a part at each tick once the fighter has been asked something in the first one.
fn followed(duel: &mut Duel, command: UnitCommand, part: &str, read: fn(PartChange) -> f32) -> Vec<f32> {
    let states = states_after(duel, command);
    states.iter().map(|state| read(change(state, part))).collect()
}

fn widest_step(numbers: &[f32]) -> f32 {
    let steps = numbers.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    // An angle that has made a whole turn starts again.
    steps.filter(|step| *step < 180.0).fold(0.0, f32::max)
}

#[test]
fn a_witch_rides_her_syringe_for_her_special_attack() {
    for library in libraries() {
        for borg in ["pl0900", "pl0908", "pl090d"] {
            let mut duel = duel(library, borg);
            let states = states_after(&mut duel, special());
            let places: BTreeSet<_> = states
                .iter()
                .map(|state| change(state, "syringe").joint)
                .collect();
            let looks: BTreeSet<_> = states.iter().map(|state| change(state, "syringe").part).collect();
            assert!(places.len() > 1, "{borg}: {places:?}");
            assert!(looks.len() > 1, "{borg}: {looks:?}");
        }
    }
}

#[test]
fn the_drills_of_a_robot_turn_faster_as_it_burrows() {
    let turn = |change: PartChange| change.rotation.expect("an angle").x;
    for library in libraries() {
        let mut duel = duel(library, "pl0401");
        let resting = followed(&mut duel, UnitCommand::default(), "right_shoulder_drill", turn);
        let working = followed(&mut duel, special(), "right_shoulder_drill", turn);
        let (resting, working) = (widest_step(&resting[1..]), widest_step(&working[1..]));
        assert!(resting > 0.0 && working > 5.0 * resting, "{resting} {working}");
    }
}

#[test]
fn the_horn_of_a_worm_swings_all_the_time() {
    let tilt = |change: PartChange| change.rotation.expect("an angle").x;
    for library in libraries() {
        for borg in ["pl0501", "pl050b", "pl050d", "pl0517"] {
            let mut duel = duel(library, borg);
            let tilts = followed(&mut duel, attack(), "horn", tilt);
            assert!(widest_step(&tilts) > 0.0, "{borg}");
        }
    }
}

#[test]
fn the_guns_of_a_winged_dragon_swing_down_to_its_target() {
    let tilt = |change: PartChange| change.rotation.expect("an angle").x;
    for library in libraries() {
        for borg in ["pl0502", "pl050e"] {
            let mut duel = duel(library, borg);
            let tilts = followed(&mut duel, attack(), "first_barrel", tilt);
            assert!(widest_step(&tilts) > 1.0, "{borg}: {tilts:?}");
        }
    }
}

#[test]
fn a_winged_dragon_goes_up_and_down_until_it_jumps() {
    const BODY: usize = 1;
    const HEIGHT: f32 = 30.0;
    /// Ticks its body takes to come back to its height once nothing moves it any more.
    const CALM_TICKS: u32 = 25;
    for library in libraries() {
        for borg in ["pl0502", "pl050e"] {
            let mut duel = duel(library, borg);
            let mut heights = |ticks: u32, stick: Vec2, jump: bool| {
                let ticks = (0..ticks).map(|_| {
                    duel.run(1, |_| UnitCommand {
                        stick,
                        jump,
                        ..UnitCommand::default()
                    });
                    duel.state(duel.fighter).joint_shifts[&BODY].y
                });
                ticks.collect::<Vec<_>>()
            };
            for stick in [Vec2::ZERO, Vec2::X] {
                let heights = heights(ATTACK_TICKS, stick, false);
                let highest = heights.iter().copied().fold(f32::MIN, f32::max);
                let lowest = heights.iter().copied().fold(f32::MAX, f32::min);
                assert!(
                    highest > 1.9 * HEIGHT && lowest < 0.1 * HEIGHT,
                    "{borg}: {heights:?}"
                );
            }
            let jump = heights(CALM_TICKS, Vec2::ZERO, true);
            assert_eq!(jump.last(), Some(&HEIGHT), "{borg}: {jump:?}");
        }
    }
}

/// Size of the second missile on the back of a rider, which is a copy of the first one.
fn second_missile(duel: &Duel) -> f32 {
    let fighter = duel.battle.unit(duel.fighter).expect("the fighter");
    let part = fighter.profile().borg.parts["second_missile"].part;
    let mut copies = fighter.pose().pose.copies().iter();
    let missile = copies.find(|copy| copy.part == part);
    missile.map_or(0.0, |missile| missile.joints[0].matrix3.x_axis.length())
}

#[test]
fn a_missile_that_a_rider_has_shot_grows_again_from_a_tenth_of_its_size() {
    // Nothing is seen of it as long as one of them lacks ammunition, and a small one as long as the other one does.
    let riders = [("pl0602_as_pl0603", 5, 0.0), ("pl060e_as_pl060f", 4, 0.1)];
    for library in libraries() {
        for (rider, away, least) in riders {
            let mut duel = duel(library, rider);
            duel.load();
            let mut sizes = Vec::new();
            for tick in 0..RELOAD_TICKS {
                duel.run(1, |_| attack_every(20)(tick));
                let left = duel.state(duel.fighter).ammunition["shot"].count;
                sizes.push((left, second_missile(&duel)));
            }
            let full = sizes[0].0;
            let sizes_from = |start: usize| sizes[start..].iter().map(|&(_, size)| size);
            let shot = sizes.iter().position(|&(left, _)| left < full);
            let shot = shot.expect("a shot");
            let missing = sizes_from(shot).take_while(|&size| size == 0.0).count();
            assert_eq!(missing, away, "{rider}");
            let grown: Vec<_> = sizes_from(shot + away).take(3).collect();
            let close = |(size, expected): (&f32, f32)| (size - expected).abs() < 0.001;
            assert!(grown.iter().zip([0.2, 0.3, 0.4]).all(close), "{rider}: {grown:?}");
            let empty = sizes.iter().filter(|&&(left, _)| left == 0);
            assert!(empty.clone().count() > away);
            for (_, size) in empty {
                assert!(close((size, least)), "{rider}: {size}");
            }
        }
    }
}

#[test]
fn the_speakers_of_a_singer_float_near_her_and_swell() {
    for library in libraries() {
        let mut duel = duel(library, "pl0904");
        let states = states_after(&mut duel, special());
        let far = states.iter().map(|state| {
            let place = change(state, "left_speaker").place.expect("a place");
            place.distance(state.position) / state.size
        });
        assert!(far.fold(0.0, f32::max) < 300.0);
        let sizes = states.iter().map(|state| size(state, "left_speaker"));
        assert!(sizes.fold(0.0, f32::max) > 1.2);
    }
}

/// The sizes of a joint after the fighter has been asked something, from the moment it is asked.
fn joint_sizes(states: &[UnitState], joint: usize) -> Vec<Vec3> {
    let sizes = states.iter().map(|state| state.joint_sizes.get(&joint).copied());
    sizes.map(|size| size.unwrap_or(Vec3::ONE)).collect()
}

/// Where the first joint of each copy of a part of the model is.
fn copies(duel: &Duel, part: usize) -> Vec<Vec3> {
    let fighter = duel.battle.unit(duel.fighter).expect("the fighter");
    let copies = fighter.pose().pose.copies().iter();
    let copies = copies.filter(|copy| copy.part == part);
    copies.map(|copy| copy.joints[0].translation.into()).collect()
}

#[test]
fn armour_settles_on_a_knight_then_blades_come_out_of_it_to_strike() {
    /// Ticks enough for the special attack to be ready.
    const LOADING_TICKS: u32 = 600;
    const KNIGHT: &str = "pl0802_as_pl0803";
    const ARMOUR: [&str; 2] = ["chest", "right_shin"];
    const BLADES: [&str; 2] = ["left_blade", "right_blade"];
    for library in libraries() {
        let mut duel = duel(library, "pl0802");
        duel.run(LOADING_TICKS, |_| UnitCommand::default());
        let states = states_after(&mut duel, special());
        let mut knights = states.iter().filter(|state| state.form == KNIGHT);
        let first = knights.next().expect("a knight");
        assert_eq!(size(first, "right_shin"), 0.0);
        let last = knights.next_back().expect("a knight that stays");
        assert_eq!(ARMOUR.map(|part| size(last, part)), [1.0; 2]);
        assert_eq!(BLADES.map(|part| size(last, part)), [0.0; 2]);
        let states = states_after(&mut duel, special());
        let blades = |state: &UnitState| BLADES.map(|part| size(state, part));
        assert!(states.iter().any(|state| blades(state).contains(&1.0)));
    }
}

#[test]
fn a_dragon_opens_the_weapons_of_its_arms_to_strike() {
    for library in libraries() {
        let mut duel = close_duel(library, "pl0800");
        let states = states_after(&mut duel, attack());
        let turns = states
            .iter()
            .filter_map(|state| change(state, "left_blade").rotation);
        assert!(turns.fold(0.0_f32, |most, turn| most.max(turn.z.abs())) > 80.0);
    }
}

#[test]
fn the_floats_of_a_diver_pop_out_beyond_their_size() {
    const FLOATS: [usize; 2] = [21, 22];
    const STRIKES: u32 = 100;
    const STRIKE_TICKS: u32 = 4;
    for library in libraries() {
        let mut duel = close_duel(library, "pl0805");
        let mut states = Vec::new();
        for _ in 0..STRIKES {
            duel.run(STRIKE_TICKS, attack_every(STRIKE_TICKS));
            states.push(duel.state(duel.fighter).clone());
        }
        for float in FLOATS {
            let sizes = joint_sizes(&states, float);
            let widths = sizes.iter().map(|size| size.x);
            let largest = widths.clone().fold(0.0, f32::max);
            let smallest = widths.fold(largest, f32::min);
            assert!(smallest < 0.1 && largest > 1.2, "{float} {sizes:?}");
        }
    }
}

#[test]
fn a_sword_is_longer_after_a_strike_and_reaches_farther() {
    const SWORD: usize = 20;
    /// How far it strikes with its first length.
    const REACH: f32 = 500.0;
    for library in libraries() {
        let mut duel = close_duel(library, "pl0706");
        let near = duel.state(duel.fighter).ranges.near;
        let states = states_after(&mut duel, attack());
        let sizes = joint_sizes(&states, SWORD);
        let last = sizes.last().expect("a tick").z;
        assert_eq!(sizes[0], Vec3::ONE);
        assert!(last > 1.2, "{last}");
        assert_eq!(duel.state(duel.fighter).ranges.near, near.max(REACH * last));
    }
}

#[test]
fn two_blades_float_around_a_samurai() {
    const BLADE: usize = 3;
    for library in libraries() {
        let mut duel = duel(library, "pl0701");
        let mut places = Vec::new();
        for _ in 0..4 {
            duel.run(ATTACK_TICKS / 4, |_| UnitCommand::default());
            let [second] = copies(&duel, BLADE)[..] else {
                panic!("one more blade");
            };
            let away = second - duel.state(duel.fighter).position;
            assert!(away.y > 100.0 && away.with_y(0.0).length() < 200.0, "{away}");
            places.push(away);
        }
        assert!(places[0].distance(places[2]) > 50.0, "{places:?}");
    }
}

#[test]
fn the_pieces_of_a_ghost_fly_apart_while_its_sword_is_away() {
    for library in libraries() {
        let mut duel = duel(library, "pl0202");
        let states = states_after(&mut duel, special());
        let far = |state: &UnitState| Some(change(state, "chest").place?.distance(state.position));
        let distances: Vec<_> = states.iter().filter_map(far).collect();
        assert!(distances.len() > 1, "{distances:?}");
        assert!(distances.last() > distances.first(), "{distances:?}");
        assert_eq!(states.last().and_then(far), None, "they come back");
    }
}

#[test]
fn the_left_hand_stays_the_usual_one_between_the_attacks_or_around_a_weapon() {
    let stands: fn(&UnitState) -> bool = |state| state.body.stance == "standing" && state.upper.is_none();
    let holds_weapon: fn(&UnitState) -> bool =
        |state| state.upper.as_ref().unwrap_or(&state.body).sequence.weapon == 1;
    for library in libraries() {
        for (borg, distance, stays) in [("pl0600", FAR, stands), ("pl0300", NEAR, holds_weapon)] {
            let mut duel = Duel::new(library, &borg.parse().expect("a valid name"), distance);
            let usual = library.borgs[&borg.parse().expect("a valid name")].parts["left_hand"].part;
            let states = states_after(&mut duel, attack());
            let mut held = states.iter().filter(|state| stays(state)).peekable();
            assert!(held.peek().is_some(), "{borg}");
            for state in held {
                assert_eq!(change(state, "left_hand").part, Some(usual), "{borg}");
            }
        }
    }
}

#[test]
fn a_tail_stays_behind_a_body_that_runs() {
    const RUNNING_TICKS: u32 = 60;
    /// How far from its body it floats at most.
    const LEASH: f32 = 300.0;
    for library in libraries() {
        for (borg, part) in [("pl000c", 1), ("pl0a0a", 1), ("pl0b07", 1)] {
            let mut duel = duel(library, borg);
            duel.run(RUNNING_TICKS, |_| UnitCommand {
                stick: Vec2::Y,
                ..UnitCommand::default()
            });
            let behind = duel.state(duel.fighter).position - copies(&duel, part)[0];
            assert!(behind.z > 10.0 && behind.length() < LEASH, "{borg} {behind}");
        }
    }
}
