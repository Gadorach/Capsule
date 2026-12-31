//! The rules and the minds know which additions are on.

use std::collections::BTreeMap;

use capsule_content::definition::common::DefinitionId;
use capsule_content::modification::ContentChoices;
use capsule_simulation::input::UnitCommand;

use crate::support::{battle, libraries_chosen, spawn};

/// A mod whose addition hastens every unit and makes those of its mind jump.
const MODS: &str = "crates/capsule_simulation/tests/real_disc/mods";
/// Ticks to reach the floor, then to jump.
const TICKS: usize = 240;

fn id(name: &str) -> DefinitionId {
    name.parse().expect("a valid name")
}

/// The pace of a unit, and whether it has jumped.
fn seen(choices: &ContentChoices) -> Vec<(f32, bool)> {
    let play = |library| {
        let mut battle = battle(library);
        let mut spawn = spawn(library, &mut battle, &id("pl0000"));
        spawn.mind = Some(id("jumper"));
        let unit = battle.spawn(spawn).expect("a borg that starts");
        let mut has_jumped = false;
        for _ in 0..TICKS {
            battle
                .advance(|_| UnitCommand::default())
                .expect("no script fails");
            let state = battle.unit(unit).expect("the unit").state();
            has_jumped |= state.body.action.as_str() == "jump";
        }
        let state = battle.unit(unit).expect("the unit").state();
        (state.tempo, has_jumped)
    };
    libraries_chosen(MODS, choices).iter().map(play).collect()
}

#[test]
fn the_rules_and_the_minds_follow_an_addition() {
    let on = ContentChoices {
        additions: BTreeMap::from([(id("haste"), true)]),
        ..ContentChoices::default()
    };
    assert!(
        seen(&ContentChoices::default())
            .iter()
            .all(|seen| *seen == (1.0, false))
    );
    let hastened = seen(&on);
    assert!(hastened.iter().all(|seen| *seen == (2.0, true)), "{hastened:?}");
}
