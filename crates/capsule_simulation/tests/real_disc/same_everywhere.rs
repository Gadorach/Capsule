//! Battles that go the same way on every computer, whatever its system and its processor.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::{fs, thread};

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_simulation::arena::Arena;
use capsule_simulation::battle::{Battle, BattleRules};
use capsule_simulation::input::UnitCommand;
use glam::Vec3;

use crate::support::{Spawner, libraries, rules_of};

/// Folder where the numbers of every tick of long battles are written, to compare them with those of another computer.
const DIGESTS_VARIABLE: &str = "CAPSULE_TEST_DIGESTS";
const STAGES: [&str; 8] = ["st00", "st01", "st03", "st04", "st05", "st08", "st45", "st0c"];
pub(crate) const SQUAD: usize = 6;
/// Ticks of a battle, and those of the battles that are compared.
const TICKS: usize = 240;
const COMPARED_TICKS: usize = 900;
/// Ticks between two looks at everything the battle writes.
const LOOK_TICKS: usize = 60;
const THREADS: usize = 6;
/// What the address of something in the memory begins with once it is written.
const ADDRESS: &str = "0x0000";

/// A battle that the machine plays alone.
pub(crate) fn battle_of(library: &ContentLibrary, number: usize, squad: &[&DefinitionId]) -> Battle {
    battle_with_rules(library, number, squad, rules_of(library))
}

fn battle_with_rules(
    library: &ContentLibrary,
    number: usize,
    squad: &[&DefinitionId],
    compiled: Arc<BattleRules>,
) -> Battle {
    let stage = STAGES[number % STAGES.len()].parse::<DefinitionId>();
    let rules = library.rules.values().next().expect("rules");
    let stage = &library.stages[&stage.expect("a valid name")];
    let arena = Arena::load(&library.assets, stage, rules.into());
    let mut battle = Battle::new(compiled, arena.expect("a valid stage"));
    let mut spawner = Spawner::new(library);
    let (mind, _) = library.minds.first_key_value().expect("a mind");
    for (place, borg) in squad.iter().enumerate() {
        let mut unit = spawner.spawn(&mut battle, borg);
        unit.team = place % 2;
        let x = (place as f32 - 2.5) * 130.0;
        let z = if unit.team == 0 { -250.0 } else { 250.0 };
        let floor = battle.arena().floor_at(x, z, f32::MAX);
        unit.position = Vec3::new(x, floor.height + 300.0, z);
        unit.mind = Some(mind.clone());
        battle.spawn(unit).expect("a borg that starts");
    }
    battle
}

#[test]
fn native_updates_match_scripted_battles() {
    for library in libraries() {
        let id = library.rules.keys().next().unwrap();
        let mut optimized = BattleRules::compile(library, id).unwrap();
        assert!(optimized.optimize_unit_updates());
        let optimized = Arc::new(optimized);
        let borgs: Vec<_> = library.own_borgs().map(|(id, _)| id).collect();
        let squads = Mutex::new(borgs.chunks(SQUAD).enumerate());
        thread::scope(|scope| {
            for _ in 0..THREADS {
                scope.spawn(|| {
                    loop {
                        let next = squads.lock().unwrap().next();
                        let Some((number, squad)) = next else { break };
                        let mut reference = battle_of(library, number, squad);
                        let mut native = battle_with_rules(library, number, squad, optimized.clone());
                        for tick in 1..=TICKS {
                            reference.advance(|_| UnitCommand::default()).unwrap();
                            native.advance(|_| UnitCommand::default()).unwrap();
                            if tick == 1 || tick % LOOK_TICKS == 0 {
                                assert_eq!(reference.digest(), native.digest(), "{squad:?} at tick {tick}");
                            }
                        }
                    }
                });
            }
        });
    }
}

#[test]
fn nothing_that_two_computers_compare_is_an_address() {
    let folder = std::env::var_os(DIGESTS_VARIABLE).map(PathBuf::from);
    let ticks = if folder.is_some() { COMPARED_TICKS } else { TICKS };
    for library in libraries() {
        let borgs: Vec<_> = library.own_borgs().map(|(id, _)| id).collect();
        let squads = Mutex::new(borgs.chunks(SQUAD).enumerate());
        let play = || {
            while let Some((number, squad)) = { squads.lock().expect("no panic").next() } {
                let mut battle = battle_of(library, number, squad);
                let mut numbers = format!("{squad:?}\n");
                for tick in 0..ticks {
                    battle
                        .advance(|_| UnitCommand::default())
                        .expect("no script fails");
                    if folder.is_some() {
                        writeln!(numbers, "{:016x}", battle.digest()).expect("a text");
                    }
                    if tick % LOOK_TICKS == 0 {
                        let written = format!("{battle:?}");
                        let address = written.find(ADDRESS);
                        let around = address.map(|place| &written[place.saturating_sub(200)..place + 20]);
                        assert_eq!(around, None, "{squad:?} after {tick} ticks");
                    }
                }
                if let Some(folder) = &folder {
                    fs::write(folder.join(format!("{number}.txt")), numbers).expect("a file");
                }
            }
        };
        thread::scope(|scope| {
            for _ in 0..THREADS {
                scope.spawn(play);
            }
        });
    }
}
