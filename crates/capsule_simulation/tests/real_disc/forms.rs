//! Borgs that turn into others.

use capsule_content::definition::audio::SoundName;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::{UnitId, UnitSound};

use crate::duel::{Duel, attack_every};
use crate::support::{battle, libraries, spawn};

/// Longest time a borg takes to turn into another one.
const TURN_TICKS: u32 = 240;
/// Longest time the special attack of a borg takes to be ready.
const LOADING_TICKS: u32 = 600;
/// Longest time the power of a borg lasts.
const POWER_TICKS: u32 = 1800;
const FAR: f32 = 2000.0;
const CLOSE: f32 = 200.0;
const ATTACK_PERIOD: u32 = 30;
const LONGEST_FIGHT: u32 = 900;
/// Longest time the blades of a flyer stay out.
const BLADES_TICKS: u32 = 120;

fn borg(duel: &Duel, unit: UnitId) -> String {
    let unit = duel.battle.unit(unit).expect("the unit stays");
    unit.profile().id.to_string()
}

fn special(tick: u32) -> UnitCommand {
    UnitCommand {
        special: tick == 0,
        ..UnitCommand::default()
    }
}

#[test]
fn prepared_forms_keep_both_fighters_independent_across_repeated_changes() {
    for library in libraries() {
        let robot = "pl0604".parse().unwrap();
        let [mut reference, mut prepared] = Duel::scripted_and_native(library, &robot, FAR);
        for (_, unit) in prepared.battle.units() {
            assert_eq!(unit.prepared_forms().count(), 2);
        }
        assert_eq!(reference.battle.digest(), prepared.battle.digest());
        prepared
            .battle
            .set_threads(capsule_simulation::battle::UnitThreads::Several);
        for tick in 0..4 * TURN_TICKS {
            let command = |_: UnitId| special(tick % TURN_TICKS);
            reference.battle.advance(command).unwrap();
            prepared.battle.advance(command).unwrap();
            assert_eq!(reference.battle.digest(), prepared.battle.digest(), "tick {tick}");
            for id in [prepared.fighter, prepared.victim] {
                assert_eq!(reference.state(id), prepared.state(id), "tick {tick}");
                if (tick + 1) % TURN_TICKS == 0 {
                    let expected = if tick / TURN_TICKS % 2 == 0 {
                        "pl0604_as_pl0605"
                    } else {
                        "pl0604"
                    };
                    assert_eq!(borg(&prepared, id), expected);
                }
            }
        }
    }
}

#[test]
fn victory_king_prepares_all_modes_from_every_starting_mode() {
    let names = ["pl0610", "pl0610_as_pl0611", "pl0610_as_pl0612"];
    for library in libraries() {
        for name in names {
            let mut battle = battle(library);
            let member = spawn(library, &mut battle, &name.parse().unwrap());
            let id = battle.spawn(member).unwrap();
            let mut forms: Vec<_> = battle
                .unit(id)
                .unwrap()
                .prepared_forms()
                .map(|p| p.id.as_str())
                .collect();
            forms.sort_unstable();
            assert_eq!(forms, names);
        }
    }
}

#[test]
fn a_borg_turns_into_its_other_form_and_back() {
    for library in libraries() {
        for (robot, tank) in [
            ("pl0604", "pl0604_as_pl0605"),
            ("pl0613", "pl0613_as_pl0614"),
            ("pl0621", "pl0621_as_pl0622"),
            ("pl080a", "pl080a_as_pl080b"),
        ] {
            let id = robot.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, FAR);
            duel.run(LOADING_TICKS, |_| UnitCommand::default());
            let health = duel.battle.unit(duel.fighter).map(|unit| unit.state().health);
            duel.run(TURN_TICKS, special);
            assert_eq!(borg(&duel, duel.fighter), tank);
            let kept = duel.battle.unit(duel.fighter).map(|unit| unit.state().health);
            assert_eq!(kept, health, "{robot} keeps its hit points");
        }
        for robot in ["pl0604", "pl0613"] {
            let id = robot.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, FAR);
            duel.run(TURN_TICKS, special);
            duel.run(TURN_TICKS, special);
            assert_eq!(borg(&duel, duel.fighter), robot);
        }
    }
}

#[test]
fn a_borg_that_arrives_in_its_other_form_counts_as_itself() {
    for library in libraries() {
        for (robot, sent) in [
            ("pl0610", "pl0610"),
            ("pl0610", "pl0610_as_pl0612"),
            ("pl0625", "pl0625_as_pl0626"),
        ] {
            let mut battle = battle(library);
            let id = sent.parse().expect("a valid name");
            let unit = spawn(library, &mut battle, &id);
            let unit = battle.spawn(unit).expect("a borg that starts");
            let unit = battle.unit(unit).expect("the unit stays");
            assert_eq!(unit.first_borg().borg.to_string(), robot);
            assert_eq!(unit.profile().base_id().to_string(), robot);
        }
    }
}

#[test]
fn a_tank_thrown_to_the_ground_is_a_robot_again() {
    for library in libraries() {
        let turn = SoundName::Named("transform".to_owned());
        for (tank, robot, is_heard) in [
            ("pl0604_as_pl0605", "pl0604", true),
            ("pl0613_as_pl0614", "pl0613", false),
        ] {
            let mut battle = battle(library);
            let [fighter, victim] = ["pl0615", tank].map(|id| {
                let id = id.parse().expect("a valid name");
                spawn(library, &mut battle, &id)
            });
            let mut duel = Duel::against(battle, fighter, victim, CLOSE);
            let mut turns = 0;
            let falls = (0..LONGEST_FIGHT).any(|tick| {
                assert_eq!(borg(&duel, duel.victim), tank);
                duel.run(1, |_| attack_every(ATTACK_PERIOD)(tick));
                let mut sounds = duel.battle.sounds().iter();
                turns += usize::from(sounds.any(|heard| {
                    let is_turn = matches!(&heard.sound, UnitSound::Played { sound, .. } if *sound == turn);
                    is_turn && heard.unit == Some(duel.victim)
                }));
                duel.state(duel.victim).body.action == "knockdown"
            });
            assert!(falls, "{tank}: {:?}", duel.victim_actions);
            assert_eq!(borg(&duel, duel.victim), robot);
            assert_eq!(turns, usize::from(is_heard), "{tank}");
        }
    }
}

#[test]
fn a_flyer_shows_the_blades_of_its_wings_while_they_cut() {
    for library in libraries() {
        for flyer in ["pl0606_as_pl0607", "pl061b"] {
            let id = flyer.parse().expect("a valid name");
            let blade = library.borgs[&id].parts["wing_blade"].part;
            let mut duel = Duel::new(library, &id, CLOSE);
            let ticks = (0..BLADES_TICKS).filter(|&tick| {
                duel.run(1, |_| attack_every(BLADES_TICKS)(tick));
                let unit = duel.battle.unit(duel.fighter).expect("the unit stays");
                unit.pose().held_parts.contains(&blade)
            });
            let ticks: Vec<_> = ticks.collect();
            assert_eq!(ticks.len(), 46, "{flyer}");
            assert!(ticks.windows(2).all(|pair| pair[1] == pair[0] + 1));
        }
    }
}

#[test]
fn a_borg_its_power_turns_into_another_one_is_itself_again_when_it_has_left_it() {
    for library in libraries() {
        let id = "pl0802".parse().expect("a valid name");
        let mut duel = Duel::new(library, &id, FAR);
        duel.run(TURN_TICKS, special);
        assert_eq!(borg(&duel, duel.fighter), "pl0802");
        duel.run(LOADING_TICKS, |_| UnitCommand::default());
        duel.run(TURN_TICKS, special);
        assert_eq!(borg(&duel, duel.fighter), "pl0802_as_pl0803");
        duel.run(POWER_TICKS, |_| UnitCommand::default());
        assert_eq!(borg(&duel, duel.fighter), "pl0802");
    }
}

#[test]
fn nothing_touches_a_hero_while_it_turns_into_its_other_form() {
    for library in libraries() {
        for hero in ["pl0802", "pl080a"] {
            let id = hero.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, FAR);
            duel.run(LOADING_TICKS, |_| UnitCommand::default());
            let turns = (0..TURN_TICKS).filter(|&tick| {
                duel.run(1, |_| special(tick));
                let state = duel.state(duel.fighter);
                let is_turning = state.body.action == "planned_special";
                assert_eq!(state.is_safe(), is_turning, "{hero} at tick {tick}");
                is_turning
            });
            assert!(turns.count() > 0, "{hero}");
            assert_ne!(borg(&duel, duel.fighter), hero);
        }
    }
}

#[test]
fn power_makes_a_robot_larger_until_it_has_left_it() {
    for library in libraries() {
        for robot in ["pl0804", "pl080c"] {
            let id = robot.parse().expect("a valid name");
            let mut duel = Duel::new(library, &id, FAR);
            duel.run(LOADING_TICKS, |_| UnitCommand::default());
            let usual = duel.state(duel.fighter).size;
            duel.run(TURN_TICKS, special);
            assert!(duel.state(duel.fighter).size > usual, "{robot}");
            duel.run(POWER_TICKS, |_| UnitCommand::default());
            assert_eq!(duel.state(duel.fighter).size, usual, "{robot}");
        }
    }
}
