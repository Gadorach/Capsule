//! What the controller of the player of a unit is asked to do when the unit is hit.

use std::collections::BTreeMap;

use capsule_content::definition::rumble::RumblePattern;
use capsule_simulation::battle::BattleEvent;

use crate::duel::{Duel, attack_every};
use crate::support::libraries;

/// Borg that strikes when it is close.
const NINJA: &str = "pl0000";
const CLOSE: f32 = 200.0;
/// Pattern of a hit the victim withstands.
const LIGHT: u32 = 0;
/// Pattern of a hit the victim reacts to.
const USUAL: u32 = 1;
/// Pattern of the end of a borg.
const STRONG: u32 = 2;

#[test]
fn only_the_victim_feels_the_hits_and_its_end() {
    for library in libraries() {
        let borg = NINJA.parse().expect("a valid name");
        let mut duel = Duel::new(library, &borg, CLOSE);
        let mut felt = BTreeMap::new();
        let (mut hits, mut defeats) = (0, 0);
        for tick in 0..1500 {
            duel.run(1, |_| attack_every(20)(tick));
            hits += duel.battle.hits().len();
            for event in duel.battle.events() {
                match event {
                    BattleEvent::Rumbled { unit, pattern } => {
                        assert_eq!(*unit, duel.victim);
                        *felt.entry(*pattern).or_insert(0) += 1;
                    }
                    BattleEvent::Defeated { .. } => defeats += 1,
                    _ => {}
                }
            }
        }
        assert!(defeats > 0 && felt[&USUAL] > 0, "{felt:?}");
        assert!(
            felt.keys()
                .all(|pattern| [LIGHT, USUAL, STRONG].contains(pattern))
        );
        assert_eq!(felt.values().sum::<usize>(), hits + felt[&STRONG], "{felt:?}");
        assert!((defeats - 1..=defeats).contains(&felt[&STRONG]), "{felt:?}");
    }
}

#[test]
fn the_disc_has_the_patterns() {
    for library in libraries() {
        let id = "rumble".parse().expect("a valid name");
        let rows = library.free_tables[&id].rows.iter().cloned();
        let patterns = rows.map(|row| row.try_into().expect("a pattern"));
        let ticks: Vec<Vec<(bool, u32)>> = patterns
            .map(|pattern: RumblePattern| {
                let steps = pattern.steps.iter();
                steps.map(|step| (step.shakes, step.ticks)).collect()
            })
            .collect();
        assert_eq!(ticks[LIGHT as usize], [(true, 10)]);
        assert_eq!(ticks[STRONG as usize], [(true, 30)]);
        assert_eq!(ticks[3], [(true, 30), (false, 3), (true, 20)]);
        assert_eq!(ticks.len(), 6);
    }
}
