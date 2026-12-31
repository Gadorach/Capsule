//! The decorations of the stages, which only some strikes hit.

use capsule_content::definition::StageDefinition;
use capsule_content::library::ContentLibrary;
use capsule_model::scene::SceneFile;
use capsule_simulation::arena::Arena;
use capsule_simulation::battle::UnitSpawn;
use capsule_simulation::input::UnitCommand;
use glam::Vec3;

use crate::duel::attack_every;
use crate::support::{battle_in, libraries, spawn};

/// A borg whose blows hit everything, and one whose blows only hit what fights or breaks.
const MACHINE: &str = "pl0401";
const SOLDIER: &str = "pl0615";
const FIGHTING_TICKS: u32 = 120;
/// Decorations that are tried.
const TRIED: usize = 6;
/// How far from the middle of a decoration a borg stands.
const DISTANCE: f32 = 300.0;
const SIDES: [Vec3; 4] = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z];

/// Where the parts of the decorations of a stage that can be hit are.
fn places(library: &ContentLibrary, stage: &StageDefinition) -> Vec<Vec3> {
    let model: SceneFile = library.assets.decode(&stage.model).expect("the model of a stage");
    let decor = stage.decor.iter();
    let places = decor.flat_map(|decor| {
        let place = model.pieces[decor.piece].place();
        let volumes = decor.strikable.iter();
        volumes.map(move |volume| place.transform_point3(volume.centre.into()))
    });
    places.collect()
}

/// Whether something that belongs to nobody takes a hit from a borg that fights another one behind some decorations.
fn hits(library: &ContentLibrary, stage: &StageDefinition, fighter: &str) -> bool {
    let rules = library.rules.values().next().expect("rules");
    let arena = Arena::load(&library.assets, stage, rules.into()).expect("a valid stage");
    let places = places(library, stage).into_iter().take(TRIED);
    let mut trials = places.flat_map(|place| SIDES.map(|side| (place, side)));
    trials.any(|(place, side)| {
        let mut battle = battle_in(library, arena.clone());
        let on_floor = |place: Vec3| place.with_y(arena.floor_at(place.x, place.z, f32::MAX).height);
        let mut enter = |borg: &str, position: Vec3, team| {
            let borg = borg.parse().expect("a valid name");
            let unit = UnitSpawn {
                position: on_floor(position),
                team,
                ..spawn(library, &mut battle, &borg)
            };
            battle.spawn(unit).expect("a borg that starts")
        };
        let fighter = enter(fighter, place + side * DISTANCE, 0);
        enter(SOLDIER, place, 1);
        let press = attack_every(10);
        (0..FIGHTING_TICKS).any(|tick| {
            let rests = UnitCommand::default();
            battle
                .advance(|unit| if unit == fighter { press(tick) } else { rests })
                .expect("no script fails");
            battle.hits().iter().any(|hit| hit.victim.is_none())
        })
    })
}

#[test]
fn only_the_blows_that_reach_the_decorations_hit_them() {
    for library in libraries() {
        let reaching = |borg: &str| {
            let borg = &library.borgs[&borg.parse().expect("a valid name")];
            borg.strikes
                .values()
                .filter(|strike| strike.reaches_decor)
                .count()
        };
        assert!(reaching(MACHINE) > 0 && reaching(SOLDIER) == 0);
        let stage = library.stages.values().next().expect("a stage");
        assert!(!places(library, stage).is_empty());
        assert!(hits(library, stage, MACHINE));
        assert!(!hits(library, stage, SOLDIER));
    }
}
