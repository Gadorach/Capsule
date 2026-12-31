//! The units speak when something happens to them, and explode once they are defeated.

use capsule_content::definition::audio::SoundName;
use capsule_content::definition::common::DefinitionId;
use capsule_simulation::battle::BattleEvent;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::{UnitId, UnitSound};

use crate::duel::{Duel, attack_every};
use crate::support::libraries;

const NINJA: &str = "pl0000";
/// Its salvo shoots with two weapons at once.
const PLANE: &str = "pl0e00";
/// Distance the first borg strikes from.
const NEAR: f32 = 200.0;
/// Distance the first borg shoots from.
const FAR: f32 = 1500.0;
/// Longest fight until a defeat.
const LONGEST_FIGHT: u32 = 3000;
/// Ticks between the explosion of a borg and its departure, then its last sound.
const LEAVING_TICKS: u32 = 16;
const SHOT: &str = "shot";
const SPECIAL: &str = "special";
/// Time in which a borg answers a button that has been pressed.
const ANSWER_TICKS: u32 = 120;
/// Buttons that tell they have no ammunition, whatever their attack is made of.
const EMPTY_BUTTONS: [(&str, &str); 10] = [
    ("pl0000", SHOT),
    ("pl0004", SHOT),
    ("pl0a02", SHOT),
    ("pl0305", SPECIAL),
    ("pl0500", SPECIAL),
    ("pl0901", SPECIAL),
    ("pl0103", SPECIAL),
    ("pl0301", SPECIAL),
    ("pl0501", SPECIAL),
    ("pl050b", SPECIAL),
];
/// Buttons that do nothing without their ammunition, and tell nothing.
const CLOSED_BUTTONS: [(&str, &str); 7] = [
    ("pl0106", SHOT),
    ("pl0107", SHOT),
    ("pl0005", SPECIAL),
    ("pl0802", SPECIAL),
    ("pl0804", SPECIAL),
    ("pl080a", SPECIAL),
    ("pl080c", SPECIAL),
];
/// Buttons that leave something behind the borg, or shoot, whatever it does.
const ASIDE: [(&str, &str); 9] = [
    ("pl0103", SPECIAL),
    ("pl0106", SHOT),
    ("pl0107", SHOT),
    ("pl0301", SPECIAL),
    ("pl0501", SPECIAL),
    ("pl050b", SPECIAL),
    ("pl050d", SPECIAL),
    ("pl0517", SPECIAL),
    ("pl0a02", SHOT),
];
const EXPLOSION_DELAY: u32 = 20;

fn duel(library: &capsule_content::library::ContentLibrary, distance: f32) -> Duel {
    Duel::new(library, &NINJA.parse().expect("a valid name"), distance)
}

/// What the units say in this tick.
fn said(duel: &Duel) -> Vec<(Option<UnitId>, String)> {
    let sounds = duel.battle.sounds().iter();
    let said = sounds.filter_map(|heard| match &heard.sound {
        UnitSound::Said(occasion) => Some((heard.unit, occasion.to_string())),
        _ => None,
    });
    said.collect()
}

#[test]
fn each_attack_is_said_once() {
    for library in libraries() {
        let mut duel = duel(library, FAR);
        let fighter = Some(duel.fighter);
        let mut attacks = Vec::new();
        for tick in 0..60 {
            duel.run(1, |_| UnitCommand {
                attack: tick == 0,
                ..UnitCommand::default()
            });
            let said = said(&duel).into_iter();
            attacks.extend(
                said.filter(|(unit, _)| *unit == fighter)
                    .map(|(_, said)| (tick, said)),
            );
        }
        assert_eq!(attacks, [(0, "attack".to_owned())]);
    }
}

/// What a borg says, and the ammunition it lacks, when one of its buttons is pressed once.
fn answer(mut duel: Duel, button: &str) -> (Vec<String>, Vec<String>) {
    let fighter = duel.fighter;
    let (mut speeches, mut lacks) = (Vec::new(), Vec::new());
    for tick in 0..ANSWER_TICKS {
        duel.run(1, |_| UnitCommand {
            attack: tick == 0 && button == SHOT,
            special: tick == 0 && button == SPECIAL,
            ..UnitCommand::default()
        });
        let said = said(&duel).into_iter();
        speeches.extend(said.filter_map(|(unit, said)| (unit == Some(fighter)).then_some(said)));
        lacks.extend(duel.battle.events().iter().filter_map(|event| match event {
            BattleEvent::OutOfAmmunition { unit, ammunition } => {
                (*unit == fighter).then(|| ammunition.clone())
            }
            _ => None,
        }));
    }
    (speeches, lacks)
}

#[test]
fn a_button_without_ammunition_is_told_instead_of_the_attack() {
    for library in libraries() {
        for (borg, button) in EMPTY_BUTTONS {
            let id: DefinitionId = borg.parse().expect("a valid name");
            let (said, lacks) = answer(Duel::without(library, &id, button, FAR), button);
            assert!(said.is_empty(), "{borg}: {said:?}");
            assert_eq!(lacks, [button], "{borg}");
        }
    }
}

#[test]
fn a_salvo_goes_on_without_what_it_lacks_and_tells_it() {
    /// Ticks the button is held, longer than the plane gathers its power.
    const HELD_TICKS: u32 = 330;
    /// Ticks in which the salvo is over.
    const SALVO_TICKS: u32 = 200;
    /// Pairs of missiles in the salvo.
    const PAIRS: u32 = 10;
    /// Shots its turrets may get back before the salvo.
    const REGAINED: usize = 2;
    for library in libraries() {
        let plane: DefinitionId = PLANE.parse().expect("a valid name");
        let mut duel = Duel::without(library, &plane, SPECIAL, FAR);
        duel.run(HELD_TICKS, |_| UnitCommand {
            special: true,
            ..UnitCommand::default()
        });
        let fighter = duel.fighter;
        let missiles = duel.state(fighter).ammunition[SHOT].count;
        let mut lacks = Vec::new();
        for _ in 0..SALVO_TICKS {
            duel.run(1, |_| UnitCommand::default());
            lacks.extend(duel.battle.events().iter().filter_map(|event| match event {
                BattleEvent::OutOfAmmunition { unit, ammunition } => {
                    (*unit == fighter).then(|| ammunition.clone())
                }
                _ => None,
            }));
        }
        let left = duel.state(fighter).ammunition[SHOT].count;
        assert!(missiles - left >= 2 * PAIRS - 2, "{missiles} then {left}");
        assert!(lacks.iter().all(|lack| lack == SPECIAL), "{lacks:?}");
        assert!(lacks.len() >= PAIRS as usize - REGAINED, "{lacks:?}");
    }
}

#[test]
fn a_button_that_waits_for_its_ammunition_tells_nothing() {
    for library in libraries() {
        for (borg, button) in CLOSED_BUTTONS {
            let id: DefinitionId = borg.parse().expect("a valid name");
            let (said, lacks) = answer(Duel::without(library, &id, button, FAR), button);
            assert!(said.is_empty() && lacks.is_empty(), "{borg}: {said:?} {lacks:?}");
        }
    }
}

#[test]
fn what_is_done_aside_is_no_attack() {
    for library in libraries() {
        for (borg, button) in ASIDE {
            let id: DefinitionId = borg.parse().expect("a valid name");
            let (said, lacks) = answer(Duel::new(library, &id, FAR), button);
            assert!(said.is_empty() && lacks.is_empty(), "{borg}: {said:?} {lacks:?}");
        }
    }
}

#[test]
fn a_defeated_unit_explodes_then_leaves() {
    for library in libraries() {
        let mut duel = duel(library, NEAR);
        let victim = Some(duel.victim);
        let fighter = Some(duel.fighter);
        let mut destroyed = None;
        let mut exploded = None;
        let mut left = None;
        let mut heard = None;
        for tick in 0..LONGEST_FIGHT {
            duel.run(1, |_| attack_every(20)(tick));
            let said = said(&duel);
            if said.contains(&(victim, "destroyed".to_owned())) {
                destroyed.get_or_insert(tick);
                assert!(!said.contains(&(victim, "hurt".to_owned())));
            }
            let explodes =
                duel.battle.events().iter().any(
                    |event| matches!(event, BattleEvent::Exploded { unit, .. } if Some(*unit) == victim),
                );
            if explodes && exploded.is_none() {
                exploded = Some(tick);
                assert!(said.contains(&(fighter, "kill".to_owned())));
            }
            if duel.state(duel.victim).is_gone {
                left.get_or_insert(tick);
            }
            let last = UnitSound::Played {
                sound: SoundName::Number(13),
                is_near: false,
            };
            if duel.battle.sounds().iter().any(|heard| heard.sound == last) {
                heard = Some(tick);
                break;
            }
        }
        let (destroyed, exploded) = (destroyed.expect("a defeat"), exploded.expect("an explosion"));
        assert!((1..=60).contains(&(exploded - destroyed)));
        assert_eq!(left, Some(exploded + LEAVING_TICKS));
        assert_eq!(heard, Some(exploded + EXPLOSION_DELAY));
    }
}
