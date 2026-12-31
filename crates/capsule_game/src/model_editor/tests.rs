//! Opens the models of the discs named by `CAPSULE_TEST_DISCS`, separated like `PATH`.

use std::cell::Cell;
use std::path::Path;
use std::sync::Arc;

use capsule_content::library::ContentLibrary;
use capsule_model::animation::ClipKey;
use capsule_model::edit::MovementOwner;
use capsule_model::interchange::{NamedScene, SceneFormat};
use capsule_model::material::TextureLayer;
use capsule_model::mesh::Mesh;
use capsule_model::scene::{LayerProperty, MaterialProperty, RootMotion, SceneFile};
use capsule_model::skeleton::{ClipMoment, Pose, PoseLayer, PoseRequest};
use capsule_model::source::{Decode, SourceFile};
use capsule_model::texture::TextureImage;
use capsule_modelling::document::{
    DocumentMaterial, DocumentTexture, ModelAssembly, ModelDocument, ModelPose, PoseMoment,
};
use capsule_modelling::exchange::{ImportKind, ImportPlace};
use capsule_modelling::mesh::EditMesh;
use capsule_modelling::movement::{KeyProperty, KeyTrack};
use capsule_modelling::operation::adding::AddShape;
use capsule_modelling::outline::{NodeSelection, OutlineNode};
use capsule_modelling::session::{EditOperation, EditSession, EditState};
use capsule_modelling::sight::PosedSurfaces;
use capsule_modelling::skeleton::JointReach;
use capsule_modelling::transform::{GestureKind, TransformStep};
use glam::{Affine3A, Vec3};

use super::catalogue::{ModelCatalogue, ModelEntry, ModelKind};
use super::saving::{ModelFile, ModelOwner};
use crate::added_files::AddedFile;
use crate::editor::EditedMod;
use crate::interface::InterfaceTexts;
use crate::tested_discs::{discs, library};

/// A folder without any mod.
const NO_MODS: &str = "no mods";
/// A borg that has several colours.
const BORG: &str = "pl0615";
/// The model of the map of the campaign, one of its zones, and the moments of its movement between which it is blue.
const MAP: &str = "story00_mdl.arc";
const ZONE: usize = 2;
const BLUE_AT: [f32; 2] = [2.0, 3.0];
/// The other moments at which the game shows it.
const OTHER_LOOKS: [f32; 5] = [0.0, 4.0, 6.0, 8.0, 10.0];
/// The first and the last zone of the map, and the piece between them that is none.
const ZONES: [usize; 2] = [2, 15];
const NO_ZONE: usize = 8;
/// A colour that no zone of the disc has.
const OWN_COLOUR: [f32; 3] = [0.25, 0.75, 0.5];
/// Movements that are played for each model.
const PLAYED: usize = 3;
/// Largest difference between the places that the editor and the game give to a joint.
const LARGEST_ERROR: f32 = 1.0e-2;
/// One model out of these many goes through the files of the other programs.
const SAMPLED: usize = 12;
/// Largest share of the size of a model that its vertices may move by when it is at rest.
const SMALL_GAP: f32 = 1.0e-3;

fn libraries() -> impl Iterator<Item = ContentLibrary> {
    let discs = discs().into_iter();
    discs.map(|disc| library(&disc).expect("the disc is supported"))
}

/// Gives `check` everything the catalogue names, but the bare files.
fn for_each_model(check: impl Fn(&ModelEntry, ModelDocument)) {
    for library in libraries() {
        let texts = InterfaceTexts::new(library.texts.clone(), Vec::new());
        let catalogue = ModelCatalogue::new(&library, &texts);
        let entries = catalogue
            .entries
            .iter()
            .filter(|entry| entry.kind != ModelKind::File);
        for entry in entries {
            let file = ModelFile::read(&library, entry, 0, Path::new(NO_MODS));
            let file = file.unwrap_or_else(|error| panic!("{}: {error:?}", entry.name));
            check(entry, file.expect("a file").written().clone());
        }
    }
}

/// Identifier of the mod that has the changes of a model.
fn holder(file: &ModelFile) -> Option<&str> {
    file.owner().map(|owner| owner.id().as_str())
}

#[test]
fn every_model_of_the_game_opens_and_moves() {
    for_each_model(|entry, document| {
        let name = &entry.name;
        // The scene of some screens has nothing but a camera or a movement.
        assert!(
            entry.kind == ModelKind::Screen || !document.parts.is_empty(),
            "{name}"
        );
        let mut assembly = ModelAssembly::default();
        let changed = assembly.follow(&document);
        assert!(changed.is_ok(), "{name}: {changed:?}");
        let moments = document.movements.iter().enumerate().take(PLAYED);
        let moments = moments.map(|(movement, moved)| (movement, moved.animation.length / 2.0));
        for movement in moments.map(Some).chain([None]) {
            let moment = PoseMoment {
                movement,
                held: &entry.figure.held,
            };
            let pose = ModelPose::new(&document, &moment);
            let surfaces = PosedSurfaces::new(&document, &assembly.meshes, &pose);
            let places = surfaces.places.iter().flatten();
            assert!(
                places.clone().all(|place| place.is_finite()),
                "{name}, {movement:?}"
            );
            if movement.is_none() {
                let gap = largest_gap(&assembly.meshes, &surfaces);
                assert!(gap < SMALL_GAP, "{name}: {gap}");
            }
        }
    });
}

#[test]
fn geometry_that_is_opened_and_left_alone_stays_the_one_of_the_disc() {
    for_each_model(|entry, mut document| {
        let name = &entry.name;
        for part in 0..document.parts.len() {
            let geometry = document.geometry(part);
            let geometry = geometry.unwrap_or_else(|error| panic!("{name}: {error}"));
            document.keep_geometry(part, geometry);
        }
        let mut assembly = ModelAssembly::default();
        let changed = assembly.follow(&document);
        assert!(changed.is_ok(), "{name}: {changed:?}");
        let surfaces = assembly.meshes.iter().zip(&document.base.model.meshes);
        for (position, (mesh, file)) in surfaces.enumerate() {
            assert!(**mesh == *file, "{name}, surface {position}");
        }
    });
}

#[test]
fn a_model_that_another_program_gives_back_as_it_was_has_no_change() {
    let count = Cell::new(0_usize);
    for_each_model(|entry, document| {
        let name = &entry.name;
        if document.surfaces.is_empty() || !count.replace(count.get() + 1).is_multiple_of(SAMPLED) {
            return;
        }
        for format in [SceneFormat::Glb, SceneFormat::Fbx, SceneFormat::Arc] {
            let file = document.write(format);
            let file = file.unwrap_or_else(|error| panic!("{name}: {error:?}"));
            let scene = NamedScene::read(&SourceFile::alone(&file));
            let scene = scene.unwrap_or_else(|error| panic!("{name}: {error:?}"));
            let pieces = scene.scene.pieces.iter();
            let mut animations = pieces.flat_map(|piece| &piece.animations);
            let has_movements = animations.any(|animation| !animation.joints.is_empty());
            let mut session = EditSession::new(document.clone(), entry.figure.held.as_slice().into());
            let done = session.perform(|state| {
                state.import_surfaces(&scene, ImportKind::Replacement, ImportPlace::default())?;
                if has_movements {
                    state.import_movements(&scene)?;
                }
                Ok(())
            });
            assert!(done.is_ok(), "{name}, {format:?}: {done:?}");
            let returned = session.document();
            assert!(returned.changes().is_none(), "{name}, {format:?}");
            assert!(returned.clip_changes().is_none(), "{name}, {format:?}");
        }
    });
}

#[test]
fn the_body_of_a_borg_moves_in_the_editor_as_in_the_game() {
    for library in libraries() {
        let texts = InterfaceTexts::new(library.texts.clone(), Vec::new());
        let catalogue = ModelCatalogue::new(&library, &texts);
        for (id, borg) in &library.borgs {
            let Some(choice) = catalogue.named(id.as_str()) else {
                continue;
            };
            let entry = &catalogue.entries[choice.entry];
            let file = ModelFile::read(&library, entry, 0, Path::new(NO_MODS));
            let file = file.unwrap_or_else(|error| panic!("{id}: {error:?}"));
            let document = file.expect("a file").written().clone();
            let steps = borg.sequences.values().flat_map(|sequence| &sequence.steps);
            let clips = borg
                .clips
                .values()
                .chain(steps.filter_map(|step| step.clip.as_ref()));
            for clip in clips.filter(|clip| clip.file.is_none() || clip.file == borg.animations) {
                let key = ClipKey {
                    group: clip.group,
                    index: clip.index,
                };
                let mut movements = document.movements.iter();
                let position = movements.position(|movement| movement.owner == MovementOwner::Body(key));
                // Some borgs name clips that their file does not have.
                let Some(position) = position else {
                    continue;
                };
                let motion = document.movements[position].motion;
                // A clip that the borg plays in several sizes is seen in the first one.
                if motion.size != clip.scale {
                    continue;
                }
                let played = &document.base_clips.iter().find(|clip| clip.key == key);
                let played = &played.expect("the clip").clip;
                let frame = played.length / 2.0;
                let pose = ModelPose::new(
                    &document,
                    &PoseMoment {
                        movement: Some((position, frame)),
                        held: &[],
                    },
                );
                let layer = PoseLayer {
                    moment: Some(ClipMoment {
                        clip: played,
                        frame,
                        scale: clip.scale,
                        mirrored_joints: None,
                        mixed: None,
                    }),
                    leaving: Vec::new(),
                    slots: None,
                };
                let game = Pose::new(&PoseRequest {
                    skeleton: &document.base.model.skeleton,
                    layers: &[layer],
                    attachments: &[],
                    turns: &[],
                    sizes: &[],
                    shifts: &[],
                    moves_root: clip.moves_model,
                });
                let moved = match motion.root {
                    RootMotion::Travel => played.root_movement(0.0, frame),
                    RootMotion::Still | RootMotion::Whole => Vec3::ZERO,
                };
                let moved = Affine3A::from_translation(moved * clip.scale);
                for (joint, (own, other)) in pose.parts[0].joints.iter().zip(game.joints()).enumerate() {
                    assert!(
                        own.abs_diff_eq(moved * *other, LARGEST_ERROR),
                        "{id}, {key:?}, joint {joint}: {own} instead of {other}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_file_of_the_player_becomes_a_model_of_a_mod() {
    for (number, library) in libraries().enumerate() {
        let mods = format!("capsule_new_model_{}_{number}", std::process::id());
        let mods = std::env::temp_dir().join(mods);
        let texts = InterfaceTexts::new(library.texts.clone(), Vec::new());
        let read = |name: &str| {
            let catalogue = ModelCatalogue::new(&library, &texts);
            let choice = catalogue.named(name).expect("a model");
            let entry = &catalogue.entries[choice.entry];
            let file = ModelFile::read(&library, entry, choice.variant, &mods);
            let file = file.expect("a valid file").expect("a file");
            (entry.kind, file.written().clone())
        };
        let (_, borg) = read(BORG);
        std::fs::create_dir_all(&mods).expect("a folder");
        let path = mods.join("Mon borg.glb");
        std::fs::write(&path, borg.write(SceneFormat::Glb).expect("a copy")).expect("a file");
        let owner = EditedMod::named("Mes modèles", &mods, &library.modifications).expect("a mod");
        for name in ["models/mon_borg.glb", "models/mon_borg_2.glb"] {
            let added = AddedFile::model(&path, &owner, &library).expect("a new model");
            assert_eq!(added.name.as_str(), name);
            let (kind, model) = read(name);
            assert_eq!(kind, ModelKind::Mod);
            assert_eq!(model.surfaces.len(), borg.surfaces.len());
            assert_eq!(model.parts.len(), borg.parts.len());
        }
        std::fs::remove_dir_all(&mods).expect("the folder of the test");
    }
}

#[test]
fn what_is_changed_is_kept_by_a_mod_in_every_colour_until_the_model_goes_back() {
    for (number, library) in libraries().enumerate() {
        let mods = format!("capsule_model_file_{}_{number}", std::process::id());
        let mods = std::env::temp_dir().join(mods);
        let texts = InterfaceTexts::new(library.texts.clone(), Vec::new());
        let catalogue = ModelCatalogue::new(&library, &texts);
        let borg = catalogue.named(BORG).expect("the borg");
        let entry = &catalogue.entries[borg.entry];
        let read = |variant: usize| {
            let file = ModelFile::read(&library, entry, variant, &mods);
            file.expect("a valid file").expect("a file")
        };
        let mut file = read(0);
        assert_eq!(holder(&file), None);
        let mut document = file.written().clone();
        assert!(file.is_written(&document));
        let part = document.surfaces[0].part;
        let mut geometry = EditMesh::clone(&document.geometry(part).expect("the geometry"));
        for vertex in geometry.vertices.values_mut() {
            vertex.position += Vec3::X;
        }
        document.keep_geometry(part, Arc::new(geometry));
        let mut session = EditSession::new(document, Arc::default());
        let shape = AddShape::default();
        let added = session.operate(EditOperation::AddSurface { part, shape });
        added.expect("a shape on the first joint");
        let document = session.document().clone();
        assert!(!file.is_written(&document));

        let named = |name| EditedMod::named(name, &mods, &library.modifications).expect("a mod");
        let (first, second) = (named("First mod"), named("Second mod"));
        let owner = |receiver| ModelOwner {
            receiver,
            mods: &mods,
        };
        let written = file.write(&document, &library, owner(&first));
        let changed = written.expect("a folder that can be written");
        assert_eq!(holder(&file), Some("first_mod"));
        assert!(file.is_written(&document));
        let files = entry.variants.iter().enumerate();
        let same: Vec<_> = files
            .filter(|(_, variant)| changed.has(&variant.asset))
            .map(|(position, _)| position)
            .collect();
        assert!(
            same.len() > 1,
            "only {same:?} of {} colours",
            entry.variants.len()
        );
        for variant in same {
            let again = read(variant);
            assert_eq!(holder(&again), Some("first_mod"));
            assert_eq!(again.written().changes(), document.changes());
            assert!(again.base().changes().is_none());
            let seen: SceneFile = library
                .model(&entry.variants[variant].asset)
                .expect("a valid file");
            let Some(shape) = seen.model.meshes.last() else {
                panic!("the model has surfaces");
            };
            assert_eq!(seen.model.meshes.len(), document.surfaces.len());
            assert_eq!(shape.material + 1, seen.model.materials.len());
            assert!(!shape.indices.is_empty());
        }

        // Another mod takes the changes, then nothing is left of them.
        let written = file.write(&document, &library, owner(&second));
        written.expect("a folder that can be written");
        let edits = library.assets.edits(&entry.variants[0].asset);
        assert_eq!(edits.expect("valid changes").len(), 1);
        assert_eq!(holder(&read(0)), Some("second_mod"));
        let base = file.base().clone();
        let written = file.write(&base, &library, owner(&second));
        assert!(!written.expect("files that go away").is_empty());
        assert_eq!((holder(&file), holder(&read(0))), (None, None));
        assert!(read(0).written().changes().is_none());
        std::fs::remove_dir_all(&mods).expect("a folder that can be removed");
    }
}

#[test]
fn joints_materials_and_images_come_back_and_are_those_of_the_game() {
    for (number, library) in libraries().enumerate() {
        let mods = format!("capsule_model_look_{}_{number}", std::process::id());
        let mods = std::env::temp_dir().join(mods);
        let texts = InterfaceTexts::new(library.texts.clone(), Vec::new());
        let catalogue = ModelCatalogue::new(&library, &texts);
        let borg = catalogue.named(BORG).expect("the borg");
        let entry = &catalogue.entries[borg.entry];
        let read = |variant: usize| {
            let file = ModelFile::read(&library, entry, variant, &mods);
            file.expect("valid files").expect("a file")
        };
        let mut file = read(0);
        let mut session = EditSession::new(file.written().clone(), Arc::default());
        let joint = |joint| OutlineNode::Joint { part: 0, joint };
        let count = session.document().parts[0].joints.len();
        let mut act = |operation| {
            session
                .operate(operation)
                .unwrap_or_else(|error| panic!("{error}"))
        };
        act(EditOperation::AddJoint { part: 0, parent: 2 });
        act(EditOperation::MoveJoints {
            kind: GestureKind::Move,
            step: TransformStep {
                translation: Vec3::X,
                ..TransformStep::default()
            },
            reach: JointReach::Branch,
        });
        act(EditOperation::SetParent {
            part: 0,
            joint: 5,
            parent: 1,
        });
        session.choose(NodeSelection::only(joint(3)));
        session.operate(EditOperation::RemoveJoints).expect("a joint");
        session.change("look", |state| {
            let document = &mut state.document;
            let picture = TextureImage::new(2, 1, vec![200; 8]);
            let taken = &mut Arc::make_mut(&mut document.textures[0]).image;
            *taken = picture.clone().in_place_of(taken);
            let own = Arc::make_mut(&mut document.materials[0]);
            own.name = Some("Armour".to_owned());
            own.material.diffuse = Vec3::new(0.1, 0.9, 0.3);
            own.material
                .layers
                .push(TextureLayer::showing(document.textures.len()));
            document.textures.push(Arc::new(DocumentTexture {
                name: None,
                image: picture,
            }));
        });
        let document = session.document().clone();
        assert_eq!(document.parts[0].joints.len(), count + 1);
        let receiver = EditedMod::named("Look", &mods, &library.modifications).expect("a mod");
        let owner = ModelOwner {
            receiver: &receiver,
            mods: &mods,
        };
        file.write(&document, &library, owner)
            .expect("a folder that can be written");
        let again = read(0);
        assert_eq!(again.written().changes(), document.changes());
        assert_eq!(again.written().clip_changes(), document.clip_changes());

        // The game has the same surfaces, joints, materials and movements as the editor.
        let seen: SceneFile = library.model(&entry.variants[0].asset).expect("a valid file");
        let mut assembly = ModelAssembly::default();
        assembly.follow(&document).expect("a valid model");
        let same = seen.model.meshes.iter().zip(&assembly.meshes);
        assert!(same.clone().all(|(seen, own)| *seen == **own), "other surfaces");
        assert_eq!(
            (seen.model.meshes.len(), seen.pieces[0].first_joint),
            (same.len(), 0)
        );
        let materials = document.materials.iter().map(|material| &material.material);
        assert!(seen.model.materials.iter().eq(materials), "other materials");
        let images = document.textures.iter().map(|texture| &texture.image);
        assert!(seen.model.textures.iter().eq(images), "other images");
        for (part, (seen, own)) in seen.pieces.iter().zip(&document.parts).enumerate() {
            let own = own.piece(document.first_joint(part)).skeleton;
            let places = seen.skeleton.joints.iter().zip(&own.joints);
            for (joint, (seen, own)) in places.enumerate() {
                assert_eq!(seen.parent, own.parent, "part {part}, joint {joint}");
                let is_same = seen.inverse_bind.abs_diff_eq(own.inverse_bind, 1.0e-3)
                    && seen.translation.abs_diff_eq(own.translation, 1.0e-3)
                    && seen.rotation.abs_diff_eq(own.rotation, 1.0e-3);
                assert!(is_same, "part {part}, joint {joint}: {seen:?} {own:?}");
            }
        }

        // The other colours have the joints, and keep their own look.
        let other = read(1);
        assert_eq!(other.written().parts[0].joints.len(), count + 1);
        assert!(other.written().changes().look.materials.is_empty());
        assert_eq!(other.written().materials.len(), document.materials.len());
        let base = file.base().clone();
        file.write(&base, &library, owner).expect("files that go away");
        assert!(read(0).written().is_same(&base));
        assert_eq!(holder(&file), None);
        std::fs::remove_dir_all(&mods).expect("a folder that can be removed");
    }
}

/// Does something to a model, and checks that it comes back from what is kept of it and that the game moves the same.
fn changed_again(name: &str, file: &ModelDocument, change: impl FnOnce(&mut ModelDocument)) -> ModelDocument {
    let mut document = file.clone();
    change(&mut document);
    let changes = document.changes();
    let resumed = file.resume(&changes);
    let resumed = resumed.unwrap_or_else(|error| panic!("{name}: {error}"));
    assert!(resumed.is_same(&document), "{name}");
    let mut game = SceneFile::clone(&file.base);
    changes.apply(&mut game).expect("the same model");
    for movement in &document.movements {
        if let MovementOwner::Part { part, index } = movement.owner {
            let of_game = &game.pieces[part].animations[index];
            assert!(*of_game == movement.animation, "{name}, {part}, {index}");
        }
    }
    document
}

/// The first material that a movement changes and that several surfaces have.
fn shared_material(document: &ModelDocument) -> Option<usize> {
    let movements = document.movements.iter();
    let changes = movements.flat_map(|movement| &movement.animation.materials);
    let changes = changes.filter(|change| change.properties().next().is_some());
    let mut materials = changes.map(|change| change.material);
    materials.find(|material| {
        let surfaces = document.surfaces.iter();
        surfaces.filter(|surface| surface.material == *material).count() > 1
    })
}

/// A model where a movement does something to two textures of a material, the second one being added, with this
/// material, if a movement of the model can.
fn with_moved_textures(document: &ModelDocument) -> Option<(ModelDocument, usize)> {
    let mut movements = document.movements.iter().enumerate();
    let (movement, material) = movements.find_map(|(movement, own)| {
        let MovementOwner::Part { part, .. } = own.owner else {
            return None;
        };
        let mut materials = document.materials_of(part).into_iter();
        let material = materials.find(|own| !document.materials[*own].material.layers.is_empty())?;
        Some((movement, material))
    })?;
    let mut document = document.clone();
    let mut look = DocumentMaterial::clone(&document.materials[material]);
    look.material.layers.insert(1, TextureLayer::showing(0));
    document.change_material(material, look);
    let mut session = EditSession::new(document, Arc::default());
    session.play(Some(movement));
    for (layer, property) in [(0, LayerProperty::Rotation), (1, LayerProperty::Position)] {
        for (frame, numbers) in [(0.0, [0.0; 3]), (4.0, [0.5, 0.25, 0.0])] {
            let property = MaterialProperty::Layer { layer, property };
            let property = KeyProperty::Material { material, property };
            let keys = EditOperation::SetNumbers {
                property,
                frame,
                numbers,
            };
            session.operate(keys).expect("a movement of the part");
        }
    }
    Some((session.document().clone(), material))
}

#[test]
fn what_the_movements_do_follows_a_copied_material_and_a_texture_that_changes_place() {
    let counts = [Cell::new(0), Cell::new(0)];
    let look = |document: &ModelDocument, movement: usize, material: usize| {
        let animation = &document.movements[movement].animation;
        let rest = &document.materials[material].material;
        let changes = animation.material(material);
        changes.map_or_else(|| rest.clone(), |changes| changes.sample(3.0, rest))
    };
    for_each_model(|entry, document| {
        let name = &entry.name;
        if let Some(material) = shared_material(&document) {
            let mut surfaces = document.surfaces.iter();
            let surface = surfaces.position(|surface| surface.material == material);
            let surface = surface.expect("a surface has the material");
            let copy = document.materials.len();
            let changed = changed_again(name, &document, |document| {
                assert_eq!(document.own_material(surface), Some(copy));
            });
            for movement in 0..document.movements.len() {
                let looks = [material, copy].map(|material| look(&changed, movement, material));
                assert_eq!(looks[0], looks[1], "{name}, {movement}");
            }
            counts[0].set(counts[0].get() + 1);
        }
        if let Some((moved, material)) = with_moved_textures(&document) {
            let changed = changed_again(name, &document, |document| {
                *document = moved.clone();
                document.remove_layer(material, 0);
            });
            for movement in 0..document.movements.len() {
                let [before, after] = [&moved, &changed].map(|document| look(document, movement, material));
                assert_eq!(before.layers[1..], after.layers, "{name}, {movement}");
            }
            counts[1].set(counts[1].get() + 1);
        }
    });
    if !discs().is_empty() {
        assert!(counts.iter().all(|count| count.get() > 0), "{counts:?}");
    }
}

/// Chooses the keys that make a zone of the map blue, with what they change, and gives one of the colours they give.
fn hold_blue(session: &mut EditSession, zone: usize) -> KeyProperty {
    let owner = MovementOwner::Part { part: zone, index: 0 };
    let mut movements = session.document().movements.iter();
    let movement = movements.position(|movement| movement.owner == owner);
    session.play(movement);
    session.go_to(BLUE_AT[1]);
    let state = session.state();
    let is_blue = |property: &KeyProperty| {
        let numbers = state.numbers(*property, BLUE_AT[0]);
        property.is_colour() && numbers.is_some_and(|[red, _, blue]| blue > 2.0 * red)
    };
    let (_, movement) = state.played().expect("the zone has a movement");
    let properties: Vec<_> = KeyTrack::all(&movement.animation)
        .map(|track| track.property)
        .collect();
    let colour = properties.into_iter().find(is_blue);
    let colour = colour.expect("the zone is blue at this moment");
    let keys = state.keys_like(colour, BLUE_AT);
    let mut nodes = NodeSelection::default();
    for (property, _) in keys.changes() {
        let node = OutlineNode::of_key_owner(property.owner(), &state.document, zone);
        nodes.add(node.expect("the zone has the material"));
    }
    session.choose(nodes);
    session.choose_keys(keys);
    colour
}

/// What gives a zone of the map its colour, with the keys that make it blue, and the player's own colour in their place.
fn recoloured(document: ModelDocument) -> (KeyProperty, EditSession) {
    let mut session = EditSession::new(document, Arc::default());
    let colour = hold_blue(&mut session, ZONE);
    let done = session.operate(EditOperation::SetKeys(OWN_COLOUR));
    done.expect("a colour that can change");
    (colour, session)
}

#[test]
fn the_colour_of_a_zone_of_the_map_is_a_key_that_comes_back() {
    for (number, library) in libraries().enumerate() {
        let mods = format!("capsule_zone_colour_{}_{number}", std::process::id());
        let mods = std::env::temp_dir().join(mods);
        let texts = InterfaceTexts::new(library.texts.clone(), Vec::new());
        let catalogue = ModelCatalogue::new(&library, &texts);
        let map = catalogue.named(MAP).expect("the map");
        let entry = &catalogue.entries[map.entry];
        let read = || {
            let file = ModelFile::read(&library, entry, map.variant, &mods);
            file.expect("valid files").expect("a file")
        };
        let of_game = || {
            let scene = library.model::<SceneFile>(&entry.variants[map.variant].asset);
            scene.expect("a valid file")
        };
        let mut file = read();
        let before = of_game();
        let (colour, mut session) = recoloured(file.written().clone());
        let document = session.document().clone();
        let receiver = EditedMod::named("Zones", &mods, &library.modifications).expect("a mod");
        let owner = ModelOwner {
            receiver: &receiver,
            mods: &mods,
        };
        file.write(&document, &library, owner)
            .expect("a folder that can be written");
        assert_eq!(read().written().changes(), document.changes());

        // The game shows the colour, and every other moment and every other piece as they were.
        let after = of_game();
        let KeyProperty::Material { material, property } = colour else {
            panic!("a joint has no colour");
        };
        let shown = |scene: &SceneFile, frame: f32| {
            let change = scene.pieces[ZONE].animations[0].material(material);
            let change = change.expect("the material changes");
            change.numbers(property, frame, &scene.model.materials[material])
        };
        for frame in BLUE_AT {
            assert_eq!(shown(&after, frame), OWN_COLOUR);
            assert_ne!(shown(&before, frame), OWN_COLOUR);
        }
        for frame in OTHER_LOOKS {
            assert_eq!(shown(&after, frame), shown(&before, frame), "frame {frame}");
        }
        let pieces = before.pieces.iter().zip(&after.pieces).enumerate();
        for (piece, (before, after)) in pieces.filter(|(piece, _)| *piece != ZONE) {
            assert_eq!(before.animations, after.animations, "piece {piece}");
        }

        // The file of the game that the editor writes has it too.
        let written = document.write(SceneFormat::Arc).expect("a file of the game");
        let written = SceneFile::decode(&SourceFile::alone(&written)).expect("a valid file");
        assert!(written.pieces[ZONE].animations[0].materials.iter().any(|change| {
            let numbers = change.numbers(property, BLUE_AT[0], &written.model.materials[change.material]);
            numbers == OWN_COLOUR
        }));

        // The change goes away as it came.
        session.undo();
        let base = file.base().clone();
        assert!(session.document().is_same(&base));
        file.write(&base, &library, owner).expect("files that go away");
        assert!(of_game() == before);
        std::fs::remove_dir_all(&mods).expect("a folder that can be removed");
    }
}

/// The colours that the movement of a zone gives at a frame.
fn zone_colours(scene: &SceneFile, zone: usize, frame: f32) -> Vec<[f32; 3]> {
    let changes = scene.pieces[zone].animations[0].materials.iter();
    let colours = changes.flat_map(|change| {
        let colours = change.properties().filter(|property| property.is_colour());
        colours.map(|property| change.numbers(property, frame, &scene.model.materials[change.material]))
    });
    colours.collect()
}

#[test]
fn the_colour_of_a_zone_of_the_map_goes_to_the_other_ones() {
    let [first, last] = ZONES;
    let zones = || (first..=last).filter(|zone| *zone != NO_ZONE);
    for library in libraries() {
        let texts = InterfaceTexts::new(library.texts.clone(), Vec::new());
        let catalogue = ModelCatalogue::new(&library, &texts);
        let map = catalogue.named(MAP).expect("the map");
        let entry = &catalogue.entries[map.entry];
        let file = ModelFile::read(&library, entry, map.variant, Path::new(NO_MODS));
        let document = file.expect("valid files").expect("a file").written().clone();

        // All of them at once.
        let (_, mut session) = recoloured(document.clone());
        let mut nodes = session.state().nodes.clone();
        zones().for_each(|zone| nodes.add(OutlineNode::Part(zone)));
        session.choose(nodes);
        let alone = session.document().clone();
        session.perform(EditState::spread_keys).expect("other zones");
        let spread = session.document().clone();
        let mut game = SceneFile::clone(&document.base);
        spread.changes().apply(&mut game).expect("the same model");
        for zone in zones() {
            let blue = zone_colours(&document.base, zone, BLUE_AT[0]);
            for frame in BLUE_AT {
                let colours = zone_colours(&game, zone, frame);
                let mut changed = blue.iter().zip(&colours).filter(|(old, new)| old != new);
                assert!(changed.clone().count() > 0, "zone {zone}");
                assert!(changed.all(|(_, new)| *new == OWN_COLOUR), "zone {zone}");
            }
            for frame in OTHER_LOOKS {
                let colours = [&document.base, &game].map(|scene| zone_colours(scene, zone, frame));
                assert_eq!(colours[0], colours[1], "zone {zone}, frame {frame}");
            }
        }
        let pieces = document.base.pieces.iter().zip(&game.pieces).enumerate();
        for (piece, (before, after)) in pieces.filter(|(piece, _)| zones().all(|zone| zone != *piece)) {
            assert_eq!(before.animations, after.animations, "piece {piece}");
        }
        session.undo();
        assert!(session.document().is_same(&alone));

        // One after the other.
        let copied = recoloured(document.clone()).1.state().copied_keys();
        let copied = copied.expect("a movement");
        let mut session = EditSession::new(alone, Arc::default());
        for zone in zones().filter(|zone| *zone != ZONE) {
            hold_blue(&mut session, zone);
            session.end_change();
            session.change("paste", |state| state.paste_keys(&copied));
        }
        assert!(session.document().is_same(&spread));
    }
}

/// Farthest a vertex of the body goes when the model is at rest, as a share of the size of the model.
fn largest_gap(meshes: &[Arc<Mesh>], surfaces: &PosedSurfaces) -> f32 {
    let surfaces = meshes.iter().zip(&surfaces.places);
    let vertices = surfaces.clone().filter(|(mesh, _)| mesh.part == 0);
    let vertices = vertices.flat_map(|(mesh, places)| mesh.vertices.iter().zip(places));
    let gaps = vertices.map(|(vertex, place)| vertex.position.distance(*place));
    let sizes = surfaces.flat_map(|(mesh, _)| &mesh.vertices);
    let size = sizes
        .map(|vertex| vertex.position.length())
        .fold(f32::MIN_POSITIVE, f32::max);
    gaps.fold(0.0, f32::max) / size
}
