use std::collections::{BTreeMap, BTreeSet};

use capsule_model::material::Material;
use capsule_model::scene::{Fitting, PieceMoment, SceneFile, ScenePiece};
use capsule_render::model::ModelResource;
use capsule_render::scene::SceneInstance;

use super::piece_look::PieceLook;
use super::piece_veil::PieceVeil;

/// Opacity of what keeps its own colours.
const OPAQUE: f32 = 1.0;

/// A scene whose pieces are placed in a battle, and its copy in the graphics card.
#[derive(Debug)]
pub struct LoadedScene {
    /// The scene.
    pub scene: SceneFile,
    /// What the graphics card draws.
    pub resource: ModelResource,
}

impl LoadedScene {
    /// A piece placed in the world, its first movement giving its colours.
    pub fn piece(&self, piece: usize, look: &PieceLook) -> Option<SceneInstance<'_>> {
        let piece = self.scene.pieces.get(piece)?;
        let animation = piece.animations.first();
        let length = animation.map(|animation| animation.length);
        let length = length.filter(|length| look.repeats && *length > 0.0);
        let moment = |moment: f32| length.map_or(moment, |length| moment % length);
        let frame = moment(look.frame);
        let mut pose = piece.pose(&PieceMoment {
            animation: animation.map(|animation| (animation, frame)),
            ..PieceMoment::default()
        });
        let root = pose.joints.first()?.inverse();
        for joint in &mut pose.joints {
            *joint = look.placement * root * *joint;
        }
        let shape = look.shape.map_or(frame, moment);
        let model = &self.scene.model;
        let vertices = animation.map(|animation| animation.changed_vertices(&model.meshes, shape));
        let materials = animation.iter();
        let materials = materials.flat_map(|animation| animation.changed_materials(&model.materials, frame));
        let mut materials: BTreeMap<_, _> = materials.collect();
        if look.opacity < OPAQUE {
            self.change(piece, &mut materials, |material| material.alpha = look.opacity);
        }
        match look.veil {
            PieceVeil::Nothing => {}
            PieceVeil::SeenThrough(opacity) => {
                self.change(piece, &mut materials, |material| {
                    *material = material.seen_through(opacity)
                });
            }
            PieceVeil::Silhouette { opacity, culling } => {
                self.change(piece, &mut materials, |material| {
                    *material = material.silhouette(opacity);
                    material.culling = culling;
                });
            }
        }
        Some(SceneInstance {
            model: &self.resource,
            first_joint: piece.first_joint,
            joints: piece.skeleton.skin(&pose.joints).collect(),
            visible_joints: pose.visible,
            materials: materials.into_iter().collect(),
            glow: look.glow,
            only_light: None,
            is_in_fog: look.is_in_fog,
            vertices: vertices.unwrap_or_default(),
            fitting: Fitting::default(),
        })
    }

    /// Changes every material of a piece.
    fn change(
        &self,
        piece: &ScenePiece,
        materials: &mut BTreeMap<usize, Material>,
        change: impl Fn(&mut Material),
    ) {
        let joints = piece.first_joint..piece.first_joint + piece.skeleton.joints.len();
        let meshes = self.scene.model.meshes.iter();
        let meshes = meshes.filter(|mesh| joints.contains(&mesh.joint));
        let positions: BTreeSet<usize> = meshes.map(|mesh| mesh.material).collect();
        for position in positions {
            if let Some(rest) = self.scene.model.materials.get(position) {
                change(materials.entry(position).or_insert_with(|| rest.clone()));
            }
        }
    }
}
