//! Borgs and stages whose files come with a mod, in each format.

use std::fs;
use std::io::Read;
use std::path::Path;

use capsule_content::asset::{AssetName, AssetReference};
use capsule_content::definition::StageDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_model::animation::AnimationSet;
use capsule_model::collision::CollisionMesh;
use capsule_model::model::Model;
use capsule_simulation::arena::Arena;
use capsule_simulation::input::UnitCommand;
use glam::Vec3;

use crate::duel::{Duel, attack_every};
use crate::support::{battle_in, libraries, libraries_filled, spawn};

/// Files exported by a modelling program: a figure with a movement of its own, and a room.
const MODELLED: &str = "../capsule_model/tests/files";
/// Joints of the figure.
const FIGURE_JOINTS: usize = 5;
/// Frames of its movement.
const WAVE_LENGTH: f32 = 60.0;
/// Borg whose files are copied under other names, and whose behaviour all the others have.
const SOLDIER: &str = "pl0615";
const MANIFEST: &str = "id = \"files\"\nname = \"Files\"\nversion = \"1.0.0\"\n";
const NEAR: f32 = 400.0;
/// Side of the room on which a pillar stands, and a place behind the pillar.
const PILLAR: f32 = 700.0;
const FAR: f32 = 1200.0;
/// Ticks before a unit stands.
const LANDING_TICKS: u32 = 240;
/// Ticks enough for some shots.
const FIGHT_TICKS: u32 = 400;

fn write(folder: &Path, name: &str, content: impl AsRef<[u8]>) {
    let path = folder.join("files").join(name);
    fs::create_dir_all(path.parent().expect("a folder")).expect("a folder of the tests");
    fs::write(path, content).expect("a file of the tests");
}

/// Writes the modelled files, the parts of the text ones being beside them in a folder of their own.
fn write_modelled(folder: &Path) {
    for (name, place) in [
        ("figure.fbx", "assets"),
        ("figure.gltf", "assets/figure"),
        ("figure.bin", "assets/figure"),
        ("tiles.png", "assets/figure"),
        ("room.fbx", "assets"),
        ("room.gltf", "assets/room"),
        ("room.bin", "assets/room"),
    ] {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join(MODELLED).join(name);
        let content = fs::read(source).expect("a file of the tests");
        write(folder, &format!("{place}/{name}"), content);
    }
}

/// A file of the disc as it is, with all it holds.
fn whole_file(library: &ContentLibrary, name: &AssetName) -> Vec<u8> {
    let mut content = Vec::new();
    let mut file = library.assets.open(name).expect("a file of the disc");
    file.read_to_end(&mut content).expect("a file of the disc");
    content
}

fn inner_file(library: &ContentLibrary, asset: &AssetReference) -> Vec<u8> {
    library.assets.read(asset).expect("a file of the disc")
}

fn id(name: &str) -> DefinitionId {
    name.parse().expect("a valid name")
}

/// The model and the movements of the borg that is copied.
fn soldier(library: &ContentLibrary) -> [&AssetReference; 2] {
    let borg = &library.borgs[&id(SOLDIER)];
    let animations = borg.animations.as_ref().expect("movements");
    [&borg.appearances[&borg.default_colour], animations]
}

/// A mod with a borg in each format.
fn write_borgs(library: &ContentLibrary, folder: &Path) {
    write(folder, "mod.toml", MANIFEST);
    write_modelled(folder);
    let files = soldier(library);
    let [model, animations] = files.map(|asset| inner_file(library, asset));
    write(folder, "assets/soldier.arc", model);
    write(folder, "assets/soldier_moves.arc", animations);
    let [model, animations] = files.map(|asset| asset.entry.expect("a file that holds others"));
    write(folder, "assets/soldier.pzz", whole_file(library, &files[0].file));
    let borg = |look: &str, movements: &str| {
        format!("based_on = \"{SOLDIER}\"\n{movements}\n[appearances]\nnormal = {{ {look} }}\n")
    };
    for (name, file) in [("of_fbx", "figure.fbx"), ("of_gltf", "figure/figure.gltf")] {
        let file = format!("file = \"{file}\"");
        let movements = format!("clips.idle = {{ file = {{ {file} }}, name = \"wave\", loop_frame = 0 }}");
        write(
            folder,
            &format!("content/borgs/{name}.toml"),
            borg(&file, &movements),
        );
    }
    let movements = "animations = { file = \"soldier_moves.arc\" }";
    let alone = borg("file = \"soldier.arc\"", movements);
    write(folder, "content/borgs/of_arc.toml", alone);
    let movements = format!("animations = {{ file = \"soldier.pzz\", entry = {animations} }}");
    let held = borg(&format!("file = \"soldier.pzz\", entry = {model}"), &movements);
    write(folder, "content/borgs/of_pzz.toml", held);
}

/// A borg of a mod shoots at another one, and touches it.
fn fight(library: &ContentLibrary, name: &str) {
    let mut duel = Duel::new(library, &id(name), NEAR);
    let health = duel.state(duel.victim).health;
    duel.run(FIGHT_TICKS, attack_every(60));
    assert!(duel.state(duel.victim).health < health, "{name}");
}

#[test]
fn a_borg_from_a_modelling_program_fights() {
    for library in libraries_filled("modelled_borgs", write_borgs) {
        for name in ["of_fbx", "of_gltf"] {
            let duel = Duel::new(&library, &id(name), NEAR);
            let profile = duel.battle.unit(duel.fighter).expect("the unit").profile();
            assert_eq!(profile.skeleton.joints.len(), FIGURE_JOINTS, "{name}");
            let wave = &profile.clips["idle"].animation;
            assert!((wave.length - WAVE_LENGTH).abs() < 0.01, "{name} {}", wave.length);
            assert!(!wave.tracks.is_empty(), "{name}");
            let played = duel.state(duel.fighter).body.animation.current();
            assert_eq!(played.map(|moment| moment.clip.as_str()), Some("idle"), "{name}");
            fight(&library, name);
        }
    }
}

#[test]
fn a_borg_in_the_files_of_the_disc_under_other_names_fights() {
    let copies = libraries_filled("copied_borgs", write_borgs);
    for (original, library) in libraries().iter().zip(&copies) {
        let files = soldier(original);
        for name in ["of_arc", "of_pzz"] {
            let borg = &library.borgs[&id(name)];
            let copy = [
                &borg.appearances["normal"],
                borg.animations.as_ref().expect("movements"),
            ];
            assert!(copy.iter().zip(files).all(|(copy, file)| copy.file != file.file));
            let model =
                |library: &ContentLibrary, asset| library.assets.decode::<Model>(asset).expect("a model");
            assert_eq!(model(library, copy[0]), model(original, files[0]), "{name}");
            let moves = |library: &ContentLibrary, asset| {
                library.assets.decode::<AnimationSet>(asset).expect("movements")
            };
            assert_eq!(moves(library, copy[1]), moves(original, files[1]), "{name}");
            fight(library, name);
        }
    }
}

/// A mod with a stage in each format, the ones of the disc being those of its first stage.
fn write_stages(library: &ContentLibrary, folder: &Path) {
    write(folder, "mod.toml", MANIFEST);
    write_modelled(folder);
    let stage = first_stage(library);
    let bounds = toml::to_string(&stage.bounds).expect("a table");
    let bounds = format!("[bounds]\n{bounds}");
    let files = [
        ("model", Some(&stage.model)),
        ("floor", Some(&stage.floor)),
        ("walls", stage.walls.as_ref()),
        ("ceiling", stage.ceiling.as_ref()),
    ];
    let (mut alone, mut held) = (String::new(), String::new());
    for (use_of_file, asset) in files {
        let asset = asset.expect("a stage of the disc");
        let entry = asset.entry.expect("a file that holds others");
        write(
            folder,
            &format!("assets/{use_of_file}.arc"),
            inner_file(library, asset),
        );
        alone += &format!("{use_of_file} = {{ file = \"{use_of_file}.arc\" }}\n");
        held += &format!("{use_of_file} = {{ file = \"stage.pzz\", entry = {entry} }}\n");
    }
    write(folder, "assets/stage.pzz", whole_file(library, &stage.model.file));
    for (name, files) in [("of_arc", alone), ("of_pzz", held)] {
        write(
            folder,
            &format!("content/stages/{name}.toml"),
            files + bounds.as_str(),
        );
    }
    for (name, file) in [("of_fbx", "room.fbx"), ("of_gltf", "room/room.gltf")] {
        // The same file is seen, stood on and run into.
        let files = ["model", "floor", "walls"].map(|role| format!("{role} = {{ file = \"{file}\" }}\n"));
        let files = files.concat();
        write(
            folder,
            &format!("content/stages/{name}.toml"),
            files + bounds.as_str(),
        );
    }
}

fn first_stage(library: &ContentLibrary) -> &StageDefinition {
    library.stages.values().next().expect("a stage")
}

fn arena(library: &ContentLibrary, stage: &StageDefinition) -> Arena {
    let margins = library.rules.values().next().expect("rules").into();
    Arena::load(&library.assets, stage, margins).expect("a valid stage")
}

#[test]
fn a_stage_of_each_format_holds_the_borgs() {
    let copies = libraries_filled("stages", write_stages);
    for (original, library) in libraries().iter().zip(&copies) {
        let stage = first_stage(original);
        let model = |library: &ContentLibrary, asset| library.assets.decode::<Model>(asset).expect("a model");
        let mesh = |library: &ContentLibrary, asset| {
            let mesh = library.assets.decode::<CollisionMesh>(asset);
            mesh.expect("a floor")
        };
        for name in ["of_arc", "of_pzz"] {
            let copy = &library.stages[&id(name)];
            assert_eq!(
                model(library, &copy.model),
                model(original, &stage.model),
                "{name}"
            );
            assert_eq!(mesh(library, &copy.floor), mesh(original, &stage.floor), "{name}");
            arena(library, copy);
        }
        for name in ["of_fbx", "of_gltf"] {
            let stage = &library.stages[&id(name)];
            assert!(!model(library, &stage.model).meshes.is_empty(), "{name}");
            let arena = arena(library, stage);
            let has_wall = |x: f32| {
                let ends = [0.0, FAR].map(|z| Vec3::new(x, 100.0, z));
                arena.wall_between(ends[0], ends[1]).is_some()
            };
            assert!(has_wall(PILLAR) && !has_wall(0.0), "{name}");
            let mut battle = battle_in(library, arena);
            let borg = spawn(library, &mut battle, &id(SOLDIER));
            let borg = battle.spawn(borg).expect("a borg that starts");
            for _ in 0..LANDING_TICKS {
                battle
                    .advance(|_| UnitCommand::default())
                    .expect("no script fails");
            }
            let state = battle.unit(borg).expect("the unit").state();
            assert!(state.grounded, "{name}");
            assert!(state.position.y.abs() < 0.01, "{name} {}", state.position);
        }
    }
}
