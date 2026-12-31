//! The colours added to the units for a moment.

use std::collections::BTreeMap;

use capsule_content::definition::common::DefinitionId;
use capsule_simulation::battle::BattleEvent;
use capsule_simulation::input::UnitCommand;
use capsule_simulation::unit::UnitId;

use crate::duel::{Duel, attack_every};
use crate::support::{libraries_with, with_frail};

const NINJA: &str = "pl0000";
const FIGHT_TICKS: u32 = 600;
/// When the unit asks for its burst for the first time, then how often.
const FIRST_CALL: u32 = 60;
const CALL_TICKS: u32 = 10;

/// The colours each unit asks for during some ticks, in order.
fn glows(
    duel: &mut Duel,
    ticks: u32,
    command: impl Fn(u32) -> UnitCommand,
) -> BTreeMap<UnitId, Vec<DefinitionId>> {
    let mut glows: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for tick in 0..ticks {
        duel.run(1, |_| command(tick));
        for event in duel.battle.events() {
            if let BattleEvent::Glowed { unit, request } = event {
                glows.entry(*unit).or_default().push(request.glow.clone());
            }
        }
    }
    glows
}

fn has(glows: &BTreeMap<UnitId, Vec<DefinitionId>>, unit: UnitId, glow: &str) -> bool {
    glows
        .get(&unit)
        .is_some_and(|glows| glows.iter().any(|id| id.as_str() == glow))
}

#[test]
fn a_unit_flashes_when_it_is_hit_then_pulses_once_it_is_defeated() {
    for library in libraries_with("none") {
        let library = with_frail(library, NINJA);
        let ninja = NINJA.parse().expect("a valid name");
        let mut duel = Duel::new(&library, &ninja, 200.0);
        let glows = glows(&mut duel, FIGHT_TICKS, attack_every(30));
        assert!(has(&glows, duel.victim, "hit"), "{glows:?}");
        assert!(has(&glows, duel.victim, "defeated"), "{glows:?}");
        assert!(!has(&glows, duel.fighter, "hit"), "{glows:?}");
        let mut asked = glows.values().flatten();
        assert!(asked.all(|glow| library.glows.contains_key(glow)));
    }
}

#[test]
fn a_unit_flashes_when_its_burst_starts() {
    for mut library in libraries_with("none") {
        let ninja = NINJA.parse().expect("a valid name");
        let mut duel = Duel::new(&library, &ninja, 200.0);
        let usual = glows(&mut duel, FIGHT_TICKS, attack_every(30));
        assert!(!has(&usual, duel.fighter, "burst"), "{usual:?}");
        for rules in library.rules.values_mut() {
            rules.burst.full = 1.0;
        }
        let mut hasty = Duel::new(&library, &ninja, 200.0);
        let burst = |tick| UnitCommand {
            burst: tick >= FIRST_CALL && tick % CALL_TICKS == 0,
            ..attack_every(30)(tick)
        };
        let hastened = glows(&mut hasty, FIGHT_TICKS, burst);
        let glows = &hastened[&hasty.fighter];
        let bursts = glows.iter().filter(|glow| glow.as_str() == "burst");
        assert_eq!(bursts.count(), 1, "{hastened:?}");
    }
}
