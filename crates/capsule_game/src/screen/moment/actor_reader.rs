use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use capsule_content::definition::PieceRetouch;
use capsule_model::material::{BlendMode, ColourSource, DepthTest, DrawTurn, Material};
use capsule_model::mesh::Vertex;
use capsule_model::scene::{PiecePose, ScenePiece};
use capsule_model::skeleton::Joint;
use capsule_screen::board::added::ShownActor;
use capsule_screen::board::{Actor, Layer};
use glam::{Affine3A, Mat3A, Vec3, Vec3A};

use super::Reading;
use super::borg_reader::borg_pieces;
use super::piece_moment::{PieceMoment, Trace};
use super::widened_piece::widened_vertices;
use crate::battle::FigurePiece;

/// What an actor of a layer shows now, nothing when it is hidden, `view` going from the scene to the camera.
///
/// A borg shows its body first, then what it holds twice.
pub(super) fn actor_moments(
    shown: &ShownActor,
    reading: Reading,
    view: &Affine3A,
    layer: &Layer,
) -> Vec<PieceMoment> {
    let actor = shown.actor.lock();
    let is_nowhere = actor
        .trail
        .as_ref()
        .is_some_and(|trail| trail.vertices().is_empty());
    if !actor.is_visible || is_nowhere {
        return Vec::new();
    }
    let Some(piece) = actor.piece() else {
        return Vec::new();
    };
    let retouch = reading.retouch(shown, &actor);
    if retouch.is_hidden {
        return Vec::new();
    }
    let mut pose = actor.pose();
    let first = pose.joints.first().copied();
    let size = actor.scale.unwrap_or(Vec3::ONE) * actor.zoom;
    if actor.faces_camera {
        face_camera(&mut pose, view, size);
    }
    if actor.leans_to_camera {
        lean_to_camera(&mut pose, view, size);
    }
    if actor.is_flat {
        turn_with_camera(&mut pose, view);
    }
    piece.face_camera(&mut pose, view);
    if retouch != PieceRetouch::NONE {
        apply_retouch(&mut pose, &retouch);
    }
    let pieces = match &actor.borg {
        Some(borg) => {
            let turned = first.zip(pose.joints.first());
            let turn = turned.map_or(Affine3A::IDENTITY, |(from, to)| *to * from.inverse());
            borg_pieces(&actor, &borg.lock(), pose, turn, view)
        }
        None => {
            let changed = changed_vertices(&actor, piece);
            let vertices = match &actor.widening {
                Some(widening) => widened_vertices(widening, &actor.scene, piece, &pose, changed),
                None => changed,
            };
            vec![FigurePiece {
                first_joint: piece.first_joint,
                joints: pose.joints,
                visible_joints: pose.visible,
                materials: Vec::new(),
                vertices,
            }]
        }
    };
    let portrait = reading.portrait(&actor);
    let moments = pieces
        .into_iter()
        .enumerate()
        .map(|(position, figure)| PieceMoment {
            key: (shown.actor.address(), position),
            model: match &portrait {
                Some(portrait) => Arc::clone(portrait),
                None => reading.models.get(&actor.source, &actor.scene),
            },
            first_joint: figure.first_joint,
            skeleton: Some(Arc::clone(&piece.skeleton)),
            first_in_skeleton: figure.first_joint - piece.first_joint,
            joints: figure.joints,
            visible_joints: figure.visible_joints,
            materials: {
                let changed = changed_materials(&actor, &retouch, piece, figure.materials);
                match &portrait {
                    Some(_) => materials_of_portrait(&actor, changed),
                    None => changed,
                }
            },
            vertices: figure.vertices,
            fitting: actor.fitting.within(layer.fitting),
            only_light: layer.only_light(&actor),
            trace: Trace::default(),
        });
    moments.collect()
}

/// Turns the Y axis of a whole piece to the camera, its X axis staying along the one of the scene.
fn face_camera(pose: &mut PiecePose, view: &Affine3A, size: Vec3) {
    let Some(&root) = pose.joints.first() else {
        return;
    };
    let towards = view.inverse().translation - root.translation;
    let ahead = towards.normalize_or(Vec3A::Y);
    let bottom = Vec3A::X.cross(ahead).normalize_or(Vec3A::Z);
    let turned = Affine3A {
        matrix3: Mat3A::from_cols(ahead.cross(bottom), ahead, bottom) * Mat3A::from_diagonal(size),
        translation: root.translation,
    };
    move_root(pose, &root, &turned);
}

/// Leans a whole piece around the X axis of the scene until its Z axis goes to the camera.
fn lean_to_camera(pose: &mut PiecePose, view: &Affine3A, size: Vec3) {
    let Some(&root) = pose.joints.first() else {
        return;
    };
    let towards = view.inverse().translation - root.translation;
    let up = towards.cross(Vec3A::X).normalize_or(Vec3A::Y);
    let turned = Affine3A {
        matrix3: Mat3A::from_cols(Vec3A::X, up, Vec3A::X.cross(up)) * Mat3A::from_diagonal(size),
        translation: root.translation,
    };
    move_root(pose, &root, &turned);
}

/// Gives a whole piece the turn of the camera, at its own size.
fn turn_with_camera(pose: &mut PiecePose, view: &Affine3A) {
    let Some(&root) = pose.joints.first() else {
        return;
    };
    let turned = Affine3A {
        matrix3: view.inverse().matrix3,
        translation: root.translation,
    };
    move_root(pose, &root, &turned);
}

/// Moves, turns and gives another size to a whole piece around its first joint.
fn apply_retouch(pose: &mut PiecePose, retouch: &PieceRetouch) {
    let Some(&root) = pose.joints.first() else {
        return;
    };
    let place = Affine3A::from_translation(root.translation.into());
    let mut matrix3 = Mat3A::from_diagonal(Vec3::splat(retouch.size));
    if retouch.stretch != PieceRetouch::NONE.stretch {
        let (_, own, _) = root.to_scale_rotation_translation();
        let own = Mat3A::from_quat(own);
        matrix3 *= own * Mat3A::from_diagonal(retouch.stretch.into()) * own.transpose();
    }
    if retouch.turn != PieceRetouch::NONE.turn {
        let turn = Joint::rotation(Vec3::from(retouch.turn).map(f32::to_radians));
        matrix3 = Mat3A::from_quat(turn) * matrix3;
    }
    let retouched = Affine3A {
        matrix3,
        translation: root.translation + Vec3A::from(retouch.shift),
    };
    move_root(pose, &place, &retouched);
}

/// Moves a whole piece so that its first joint goes from a place to another one.
fn move_root(pose: &mut PiecePose, from: &Affine3A, to: &Affine3A) {
    let change = *to * from.inverse();
    for joint in &mut pose.joints {
        *joint = change * *joint;
    }
}

/// Vertices of the meshes that change shape.
fn changed_vertices(actor: &Actor, piece: &ScenePiece) -> Vec<(usize, Vec<Vertex>)> {
    if let Some(trail) = &actor.trail {
        return vec![(0, trail.vertices().to_vec())];
    }
    let moment = actor.shape.unwrap_or(actor.frame);
    let movement = actor.movement().or_else(|| piece.animations.first());
    let meshes = &actor.scene.model.meshes;
    let changed = movement.map(|movement| movement.changed_vertices(meshes, moment));
    changed.unwrap_or_default()
}

/// Materials the movement, the settings and the retouch of an actor change, `own` being those that already differ.
fn changed_materials(
    actor: &Actor,
    retouch: &PieceRetouch,
    piece: &ScenePiece,
    own: Vec<(usize, Material)>,
) -> Vec<(usize, Material)> {
    let rest = &actor.scene.model.materials;
    let mut changed: BTreeMap<_, _> = own.into_iter().collect();
    let movement = match actor.look {
        Some(_) => actor.movement().or_else(|| piece.animations.first()),
        None => actor.movement(),
    };
    let moment = actor.look.unwrap_or(actor.frame);
    for animation in movement.iter().flat_map(|movement| &movement.materials) {
        if let Some(material) = rest.get(animation.material) {
            changed.insert(animation.material, animation.sample(moment, material));
        }
    }
    if let Some((trail, material)) = actor.trail.as_ref().zip(rest.first()) {
        changed.insert(0, trail.paint(material));
    }
    let is_painted = actor.paint.is_some() || actor.shade.is_some() || actor.cover.is_some();
    let look = Look {
        colour: actor.colour * Vec3::from(retouch.colour),
        opacity: actor.opacity * retouch.opacity,
    };
    let is_tinted = look.opacity < 1.0 || look.colour != Vec3::ONE || is_painted;
    if is_tinted || actor.is_over_all || actor.is_early {
        for position in materials_of(actor, piece) {
            let Some(material) = rest.get(position) else {
                continue;
            };
            let material = changed.entry(position).or_insert_with(|| material.clone());
            tint(material, actor, look);
        }
    }
    changed.into_iter().collect()
}

/// The changes of the only surface of the picture that takes the place of an icon, from those of the icon.
fn materials_of_portrait(actor: &Actor, changed: Vec<(usize, Material)>) -> Vec<(usize, Material)> {
    let surface = actor
        .scene
        .surface_of(actor.piece)
        .map(|surface| surface.material);
    let own = changed
        .into_iter()
        .filter(|(position, _)| Some(*position) == surface);
    own.map(|(_, material)| (0, material.with_only_picture()))
        .collect()
}

/// What the colours and the opacity of something are multiplied by.
#[derive(Debug, Clone, Copy)]
struct Look {
    colour: Vec3,
    opacity: f32,
}

/// Positions of the materials of a piece.
fn materials_of(actor: &Actor, piece: &ScenePiece) -> impl Iterator<Item = usize> {
    let joints: Range<usize> = piece.first_joint..piece.first_joint + piece.skeleton.joints.len();
    let meshes = actor.scene.model.meshes.iter();
    let mut materials: Vec<usize> = meshes
        .filter(|mesh| joints.contains(&mesh.joint))
        .map(|mesh| mesh.material)
        .collect();
    materials.sort_unstable();
    materials.dedup();
    materials.into_iter()
}

fn tint(material: &mut Material, actor: &Actor, look: Look) {
    if let Some(cover) = actor.cover {
        material.diffuse = cover;
        material.colour_source = ColourSource::Material;
        material.is_lit = false;
        material.has_specular = false;
        material.layers.clear();
    }
    material.diffuse = actor.paint.unwrap_or(material.diffuse) * look.colour;
    material.ambient = actor.shade.unwrap_or(material.ambient) * look.colour;
    material.alpha *= look.opacity;
    if look.opacity < 1.0 && material.blend == BlendMode::Opaque {
        material.blend = BlendMode::Alpha;
        material.turn = DrawTurn::Last;
    }
    if actor.is_over_all {
        material.depth_test = DepthTest::Anywhere;
    }
    if actor.is_early {
        material.turn = DrawTurn::First;
    }
}
