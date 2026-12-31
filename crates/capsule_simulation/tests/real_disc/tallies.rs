//! What a battle remembers of what the units have done.

use capsule_content::definition::borg::combat::StrikeDefinition;
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::{BattleEvent, UnitTally};
use capsule_simulation::unit::UnitId;

use crate::duel::{Duel, attack_every};
use crate::support::{libraries, libraries_with};

/// Borg that strikes when it is close and shoots when it is far.
const NINJA: &str = "pl0000";
const CLOSE: f32 = 200.0;
const FAR: f32 = 1500.0;

fn tally(duel: &Duel, unit: UnitId) -> UnitTally {
    *duel.battle.tally(unit).expect("a unit of the battle")
}

#[test]
fn what_a_unit_does_is_what_the_other_one_receives() {
    for library in libraries() {
        let borg = NINJA.parse().expect("a valid name");
        let mut duel = Duel::new(library, &borg, CLOSE);
        duel.run(1500, attack_every(20));
        let (fighter, victim) = (tally(&duel, duel.fighter), tally(&duel, duel.victim));
        assert!(fighter.attacks > 0 && fighter.has_struck_first);
        assert!(fighter.hits > 0 && fighter.hits <= fighter.attacks);
        assert!(victim.threats > 0 && victim.threats <= fighter.attacks);
        assert_eq!(fighter.hits, victim.struck + victim.struck_by_chance);
        assert!(fighter.damage_given > 0.0);
        assert_eq!(fighter.damage_given, victim.damage_taken);
        assert!(fighter.defeats > 0);
        assert_eq!(fighter.defeats, victim.losses);
        assert_eq!(fighter.energy_destroyed, victim.energy_lost);
        assert_eq!((victim.attacks, victim.has_struck_first), (0, false));
        assert_eq!((fighter.losses, fighter.damage_taken), (0, 0.0));
    }
}

/// What both sides count of a duel whose strikes have all been changed.
fn changed_duel(
    library: &mut ContentLibrary,
    change: impl Fn(&mut StrikeDefinition),
) -> (UnitTally, UnitTally) {
    let borg = NINJA.parse().expect("a valid name");
    let strikes = &mut library.borgs.get_mut(&borg).expect("a known borg").strikes;
    strikes.values_mut().for_each(change);
    let mut duel = Duel::new(library, &borg, CLOSE);
    duel.run(1500, attack_every(20));
    (tally(&duel, duel.fighter), tally(&duel, duel.victim))
}

#[test]
fn some_hits_only_count_for_the_unit_that_receives_them() {
    for mut library in libraries_with("none") {
        let (fighter, victim) = changed_duel(&mut library, |strike| strike.is_incidental = true);
        assert!(fighter.has_struck_first && fighter.damage_given > 0.0);
        assert_eq!((fighter.hits, victim.struck), (0, 0));
        assert!(victim.struck_by_chance > 0);
    }
}

#[test]
fn hits_that_are_not_felt_are_not_counted() {
    for mut library in libraries_with("none") {
        let (fighter, victim) = changed_duel(&mut library, |strike| strike.is_unfelt = true);
        assert!(!fighter.has_struck_first && fighter.damage_given > 0.0);
        assert_eq!((fighter.hits, victim.struck, victim.struck_by_chance), (0, 0, 0));
        assert_eq!(fighter.damage_given, victim.damage_taken);
    }
}

#[test]
fn an_attack_without_ammunition_is_told_once() {
    /// Ticks between two attacks, longer than one of them.
    const PERIOD: u32 = 60;
    for library in libraries() {
        let borg = NINJA.parse().expect("a valid name");
        let mut duel = Duel::new(library, &borg, FAR);
        let shots = duel.state(duel.fighter).ammunition["shot"].count;
        let mut told = Vec::new();
        for attack in 0..=shots {
            for tick in 0..PERIOD {
                duel.run(1, |_| attack_every(PERIOD)(tick));
                told.extend(duel.battle.events().iter().filter_map(|event| match event {
                    BattleEvent::OutOfAmmunition { unit, ammunition } => {
                        Some((attack, *unit, ammunition.clone()))
                    }
                    _ => None,
                }));
            }
        }
        assert_eq!(told, [(shots, duel.fighter, "shot".to_owned())]);
    }
}
