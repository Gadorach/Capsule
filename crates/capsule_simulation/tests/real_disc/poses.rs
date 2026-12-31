//! What the borgs play while they fight.

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::thread;

use capsule_simulation::battle::BattleUnit;
use capsule_simulation::input::UnitCommand;

use crate::same_everywhere::{SQUAD, battle_of};
use crate::support::libraries;

/// Ticks of a battle.
const TICKS: usize = 900;
const THREADS: usize = 4;
/// How many borgs further each squad takes the next of its members, for borgs of several families to meet.
const STEP: usize = 7;
/// What a borg that another one carries does.
const RIDING: &str = "ride";

/// What a unit does without any clip, or nothing when it plays one.
///
/// Those that have no clip at all are vehicles and buildings, and one that rides another one is a part of its body.
fn clipless(unit: &BattleUnit) -> Option<String> {
    let profile = unit.profile();
    let body = &unit.state().body;
    let is_still = profile.clips.is_empty() || body.action == RIDING;
    (!is_still && body.animation.current().is_none())
        .then(|| format!("{} {} {}", profile.id, body.role, body.action))
}

#[test]
fn a_clip_always_moves_a_borg() {
    for library in libraries() {
        let borgs: Vec<_> = library.borgs.keys().collect();
        let squads = (0..borgs.len().div_ceil(SQUAD)).map(|squad| {
            let members = (0..SQUAD).map(|member| (squad * SQUAD + member) * STEP % borgs.len());
            members.map(|member| borgs[member]).collect::<Vec<_>>()
        });
        let squads = Mutex::new(squads.enumerate());
        let still = Mutex::new(BTreeSet::new());
        let play = || {
            while let Some((number, squad)) = { squads.lock().expect("no panic").next() } {
                let mut battle = battle_of(library, number, &squad);
                for _ in 0..TICKS {
                    battle
                        .advance(|_| UnitCommand::default())
                        .expect("no script fails");
                    let found = battle.units().filter_map(|(_, unit)| clipless(unit));
                    still.lock().expect("no panic").extend(found);
                }
            }
        };
        thread::scope(|scope| {
            for _ in 0..THREADS {
                scope.spawn(play);
            }
        });
        let still = still.into_inner().expect("no panic");
        assert!(still.is_empty(), "{still:#?}");
    }
}
