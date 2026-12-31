use std::collections::BTreeMap;
use std::iter;
use std::sync::Arc;

use capsule_model::model::Model;
use capsule_model::scene::Fitting;
use capsule_model::scene::PieceAnimation;
use capsule_model::skeleton::{Pose, PoseRequest};
use capsule_render::scene::SceneInstance;
use glam::{Affine3A, Vec3};

use super::loaded_scene::LoadedScene;
use super::posed_figure::{FigurePiece, PosedFigure};
use super::snapshot::PosedUnit;

/// A model whose parts are the pieces of a scene.
#[derive(Debug)]
pub struct LoadedModel {
    scene: Arc<LoadedScene>,
    /// The movement of its own that each part can play, by the number of the part.
    pub movements: BTreeMap<usize, PieceAnimation>,
}

impl LoadedModel {
    /// The model of a scene, whose parts can play the first movement of their piece.
    pub fn new(scene: Arc<LoadedScene>) -> Self {
        let pieces = scene.scene.pieces.iter().enumerate();
        let movements = pieces.filter_map(|(part, piece)| Some((part, piece.animations.first()?.clone())));
        Self {
            movements: movements.collect(),
            scene,
        }
    }

    /// The model.
    pub fn model(&self) -> &Model {
        &self.scene.scene.model
    }

    /// The whole model at rest, placed in the world.
    pub fn at_rest(&self, placement: Affine3A) -> SceneInstance<'_> {
        let pose = Pose::new(&PoseRequest {
            skeleton: &self.model().skeleton,
            layers: &[],
            attachments: &[],
            turns: &[],
            sizes: &[],
            shifts: &[],
            moves_root: true,
        });
        SceneInstance {
            model: &self.scene.resource,
            first_joint: 0,
            joints: self
                .model()
                .skeleton
                .skin(pose.placed(placement).joints())
                .collect(),
            visible_joints: vec![true; self.model().skeleton.joints.len()],
            materials: Vec::new(),
            glow: Vec3::ZERO,
            only_light: None,
            is_in_fog: true,
            vertices: Vec::new(),
            fitting: Fitting::default(),
        }
    }

    /// A unit in its pose with its double, each one followed by the parts it has several times.
    ///
    /// `opacity` is given when the unit is seen through, and `glow` is added to its colours.
    pub fn posed(&self, posed: &PosedUnit, opacity: Option<f32>, glow: Vec3) -> Vec<SceneInstance<'_>> {
        let (model, movements) = (self.model(), &self.movements);
        let unit = PosedFigure {
            model,
            movements,
            pose: &posed.pose,
            visible_parts: &posed.visible_parts,
            surfaces: &posed.surfaces,
            veiled_parts: &posed.veiled_parts,
            opacity,
        };
        let double = posed.double.as_ref().map(|double| PosedFigure {
            model,
            movements,
            pose: &double.pose,
            visible_parts: &double.visible_parts,
            surfaces: &[],
            veiled_parts: &[],
            opacity: double.opacity.or(opacity),
        });
        let mut instances = Vec::new();
        for figure in iter::once(unit).chain(double) {
            instances.extend(figure.pieces().map(|piece| self.instance(piece, glow)));
        }
        instances
    }

    fn instance(&self, piece: FigurePiece, glow: Vec3) -> SceneInstance<'_> {
        let skeleton = &self.model().skeleton;
        SceneInstance {
            model: &self.scene.resource,
            first_joint: piece.first_joint,
            joints: skeleton.skin_from(piece.first_joint, &piece.joints).collect(),
            visible_joints: piece.visible_joints,
            materials: piece.materials,
            glow,
            only_light: None,
            is_in_fog: true,
            vertices: piece.vertices,
            fitting: Fitting::default(),
        }
    }
}
