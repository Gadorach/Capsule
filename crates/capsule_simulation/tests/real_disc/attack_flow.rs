//! How the attacks of a borg begin, take the place of each other and end.

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitState;
use glam::Vec2;

use crate::attack_start::AttackStart;
use crate::duel::Duel;
use crate::support::{libraries, libraries_with};

/// Far enough for a borg to shoot rather than strike.
const FAR: f32 = 1600.0;
/// Within reach of every strike that is tried.
const NEAR: f32 = 300.0;
/// Ticks a borg holds its jump for before it shoots in the air.
const JUMP_TICKS: u32 = 24;
/// Ticks from a press to the next one.
const PRESS_PERIOD: u32 = 4;
/// Longer than any attack that is tried lasts.
const LONGEST_ATTACK: u32 = 300;

fn attack() -> UnitCommand {
    UnitCommand {
        attack: true,
        ..UnitCommand::default()
    }
}

fn special() -> UnitCommand {
    UnitCommand {
        special: true,
        ..UnitCommand::default()
    }
}

fn duel(library: &ContentLibrary, borg: &str, distance: f32) -> Duel {
    Duel::untouched(library, &borg.parse().expect("a valid name"), distance)
}

/// What the fighter is at the end of each tick.
fn play(duel: &mut Duel, ticks: u32, command: impl Fn(u32) -> UnitCommand) -> Vec<UnitState> {
    let units = (0..ticks).map(|tick| {
        duel.run(1, |_| command(tick));
        duel.state(duel.fighter).clone()
    });
    units.collect()
}

/// Presses once, then lets go.
fn once(command: UnitCommand) -> impl Fn(u32) -> UnitCommand {
    move |tick| {
        if tick == 0 {
            command
        } else {
            UnitCommand::default()
        }
    }
}

/// The roles its whole body plays, each of them once in a row.
fn roles(units: &[UnitState]) -> Vec<String> {
    let mut roles: Vec<_> = units.iter().map(|unit| unit.body.role.to_string()).collect();
    roles.dedup();
    roles
}

#[test]
fn an_attack_that_ends_on_the_floor_leaves_its_unit_upright() {
    let attacks = [
        ("pl0a07", "near", 0, NEAR, attack()),
        ("pl0506", "shot_in_air", JUMP_TICKS, FAR, attack()),
        ("pl0512", "shot_in_air", JUMP_TICKS, FAR, attack()),
    ];
    for library in libraries() {
        for (borg, role, jump_ticks, distance, button) in attacks {
            let mut duel = duel(library, borg, distance);
            duel.run(jump_ticks, |_| UnitCommand {
                jump: true,
                ..UnitCommand::default()
            });
            let roles = roles(&play(&mut duel, LONGEST_ATTACK, once(button)));
            let played = roles.iter().position(|played| played == role);
            let next = played.and_then(|played| roles.get(played + 1));
            assert_eq!(next.map(String::as_str), Some("idle"), "{borg}: {roles:?}");
        }
    }
}

#[test]
fn a_unit_that_shoots_as_it_walks_stays_on_the_floor() {
    let run = |tick: u32| UnitCommand {
        stick: Vec2::NEG_X,
        attack: tick.is_multiple_of(PRESS_PERIOD),
        ..UnitCommand::default()
    };
    for library in libraries() {
        let mut duel = duel(library, "pl0904", FAR);
        let units = play(&mut duel, LONGEST_ATTACK, run);
        assert!(units.iter().any(|unit| unit.body.role.starts_with("shot")));
        assert!(units.iter().all(|unit| unit.grounded), "{:?}", roles(&units));
    }
}

#[test]
fn a_worm_lets_its_line_out_in_the_middle_of_a_shot() {
    for library in libraries() {
        let mut duel = duel(library, "pl0501", FAR);
        let before = play(&mut duel, 4, once(attack()));
        assert!(!duel.state(duel.fighter).held.contains("special"));
        let after = play(&mut duel, 4, once(special()));
        assert!(duel.state(duel.fighter).held.contains("special"));
        assert_eq!(roles(&before), ["shot"]);
        assert_eq!(roles(&after), ["shot"]);
    }
}

#[test]
fn a_special_attack_without_ammunition_does_not_keep_its_unit_in_the_air() {
    for library in libraries() {
        let borg = "pl0104".parse().expect("a valid name");
        let climbs = |mut duel: Duel| {
            AttackStart::Airborne.reach(&mut duel);
            let units = play(&mut duel, LONGEST_ATTACK, once(special()));
            let aiming = units.iter().filter(|unit| unit.body.role.starts_with("special"));
            aiming
                .take(20)
                .map(|unit| unit.vertical_speed)
                .collect::<Vec<_>>()
        };
        let empty = climbs(Duel::without(library, &borg, "special", FAR));
        let loaded = climbs(Duel::untouched(library, &borg, FAR));
        assert!(empty.is_sorted_by(|one, next| one > next), "{empty:?}");
        assert!(
            loaded[1..].iter().all(|climb| *climb > empty[empty.len() - 1]),
            "{loaded:?}"
        );
    }
}

#[test]
fn a_borg_without_any_special_shot_left_does_not_try_it() {
    for library in libraries() {
        let borg = "pl0620".parse().expect("a valid name");
        let mut duel = Duel::without(library, &borg, "special", FAR);
        let roles = roles(&play(&mut duel, 20, once(special())));
        assert!(!roles.iter().any(|role| role.starts_with("special")), "{roles:?}");
    }
}

#[test]
fn a_shot_keeps_the_special_button_from_ending_a_rush() {
    for library in libraries() {
        let rush = |shoots: bool| {
            let mut duel = duel(library, "pl0502", FAR);
            let units = play(&mut duel, 60, |tick| match tick {
                0 | 24 => special(),
                20 if shoots => attack(),
                _ => UnitCommand::default(),
            });
            units.iter().filter(|unit| unit.body.role == "swoop").count()
        };
        let (alone, shooting) = (rush(false), rush(true));
        assert!(
            shooting > alone,
            "{shooting} ticks with a shot, {alone} without any"
        );
    }
}

#[test]
fn a_clip_that_waits_stays_on_its_first_frame_while_it_takes_the_place_of_the_last_one() {
    let attacks = [
        ("pl0209", "near", AttackStart::Standing, 6),
        ("pl0109", "near_landing", AttackStart::Landing, 7),
    ];
    for library in libraries() {
        for (borg, role, start, still_ticks) in attacks {
            let mut duel = duel(library, borg, NEAR);
            start.reach(&mut duel);
            let units = play(&mut duel, 10, once(attack()));
            assert_eq!(roles(&units), [role], "{borg}");
            let frames: Vec<_> = units.iter().map(|unit| unit.body.animation.frame()).collect();
            let still = frames.iter().take_while(|&&frame| frame == frames[0]).count();
            assert_eq!(still, still_ticks, "{borg}: {frames:?}");
        }
    }
}

#[test]
fn a_strike_takes_the_place_of_a_shot_that_began_in_a_rush_as_if_it_began_in_it() {
    const RUSH_TICKS: u32 = 20;
    for library in libraries() {
        for borg in ["pl0a05", "pl0a0a"] {
            let mut duel = duel(library, borg, FAR);
            let units = play(&mut duel, 60, |tick| UnitCommand {
                special: tick == 0,
                attack: tick >= RUSH_TICKS && tick.is_multiple_of(PRESS_PERIOD),
                ..UnitCommand::default()
            });
            let roles = roles(&units);
            let strike = roles.iter().position(|role| role.starts_with("near"));
            let strike = strike.expect("a target within reach");
            assert!(roles[strike - 1].starts_with("shot"), "{borg}: {roles:?}");
            assert_eq!(roles[strike], "near_in_boost", "{borg}: {roles:?}");
        }
    }
}

#[test]
fn a_hastened_unit_ends_the_shots_that_end_as_they_leave() {
    const PACE: &str = "1.5";
    for mut library in libraries_with("none") {
        for rules in library.rules.values_mut() {
            let tempo = rules.time.0.iter_mut().find(|(name, _)| name == "tempo");
            tempo.expect("a pace").1 = PACE.into();
        }
        for borg in ["pl0100", "pl0105", "pl0108"] {
            // The unit goes one or two steps ahead in turn, and the shot leaves in either of them.
            for delay in 0..4 {
                let mut duel = duel(&library, borg, FAR);
                duel.run(delay, |_| UnitCommand::default());
                let units = play(&mut duel, LONGEST_ATTACK, once(attack()));
                let roles = roles(&units);
                assert!(roles.iter().any(|role| role == "shot"), "{borg}: {roles:?}");
                assert_eq!(roles.last().expect("a role"), "idle", "{borg}: {roles:?}");
            }
        }
    }
}

#[test]
fn only_some_weapons_cut_the_landing_of_a_unit_that_recovers() {
    for library in libraries() {
        for (borg, cuts_landing) in [("pl0204", true), ("pl0900", true), ("pl0600", false)] {
            let mut duel = duel(library, borg, FAR);
            let id: DefinitionId = borg.parse().expect("a valid name");
            let weapon = &library.borgs[&id].weapons["special"];
            assert_eq!(weapon.cuts_landing, cuts_landing, "{borg}");
            AttackStart::Airborne.reach(&mut duel);
            let units = play(&mut duel, LONGEST_ATTACK, |tick| UnitCommand {
                special: tick.is_multiple_of(2),
                ..UnitCommand::default()
            });
            let landing = units.iter().skip_while(|unit| unit.body.role != "land");
            let ticks = landing.take_while(|unit| unit.body.role == "land").count();
            assert!(ticks > 0, "{borg}: {:?}", roles(&units));
            assert_eq!(ticks <= 2, cuts_landing, "{borg}: {ticks} {:?}", roles(&units));
        }
    }
}

#[test]
fn what_some_attacks_spend_only_comes_back_once_they_are_over() {
    for library in libraries() {
        let mut duel = duel(library, "pl0904", FAR);
        let full = duel.state(duel.fighter).ammunition["special"].count;
        let units = play(&mut duel, LONGEST_ATTACK, once(special()));
        let reload = |unit: &UnitState| unit.ammunition["special"].reload_ticks;
        let after = units
            .iter()
            .skip_while(|unit| unit.ammunition["special"].count == full);
        let (during, over): (Vec<_>, Vec<_>) = after.partition(|unit| unit.body.role == "special");
        assert!(during.len() > 10, "{}", during.len());
        assert!(during.iter().all(|unit| reload(unit) == 0.0));
        assert!(over.iter().any(|unit| reload(unit) > 0.0));
    }
}
