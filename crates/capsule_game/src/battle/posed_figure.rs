use std::collections::BTreeMap;
use std::iter;

use capsule_model::material::Material;
use capsule_model::mesh::Vertex;
use capsule_model::model::Model;
use capsule_model::scene::PieceAnimation;
use capsule_model::skeleton::Pose;
use capsule_simulation::unit::{PartSurface, VeiledPart};
use glam::Affine3A;

/// Part of a model that holds the others.
const BODY_PART: usize = 0;

/// A model in one pose.
#[derive(Debug, Clone, Copy)]
pub struct PosedFigure<'a> {
    /// The model.
    pub model: &'a Model,
    /// The movement of its own that each part can play, by the number of the part.
    pub movements: &'a BTreeMap<usize, PieceAnimation>,
    /// Its joints.
    pub pose: &'a Pose,
    /// Whether each part of the model is drawn.
    pub visible_parts: &'a [bool],
    /// The parts that play their own movement.
    pub surfaces: &'a [PartSurface],
    /// The parts that are seen through, whatever the rest of it is.
    pub veiled_parts: &'a [VeiledPart],
    /// How little it is seen through, or nothing when it is not.
    pub opacity: Option<f32>,
}

/// The body of a figure, or a part it has once more.
#[derive(Debug, Clone, Default)]
pub struct FigurePiece {
    /// Position in the model of its first joint.
    pub first_joint: usize,
    /// Place of each of its joints.
    pub joints: Vec<Affine3A>,
    /// Whether each of them is drawn.
    pub visible_joints: Vec<bool>,
    /// What replaces the materials of the model, with their positions in it.
    pub materials: Vec<(usize, Material)>,
    /// What replaces the vertices of its meshes, with their positions in it.
    pub vertices: Vec<(usize, Vec<Vertex>)>,
}

impl PosedFigure<'_> {
    /// The body, followed by the parts it has several times.
    pub fn pieces(&self) -> impl Iterator<Item = FigurePiece> {
        let surfaces = self.surfaces.iter();
        let of_body = surfaces.clone().filter(|surface| surface.held.copy == 0);
        let body = FigurePiece {
            first_joint: 0,
            joints: self.pose.joints().to_vec(),
            visible_joints: self.visible_joints(),
            ..self.painted(of_body, self.opacity)
        };
        let copies = self.pose.copies().iter().map(move |copy| {
            let own = surfaces.clone().filter(|surface| surface.held == copy.held());
            let mut veiled = self.veiled_parts.iter();
            let veiled = veiled.find(|veiled| veiled.held == copy.held());
            FigurePiece {
                first_joint: copy.first_joint,
                joints: copy.joints.clone(),
                visible_joints: vec![true; copy.joints.len()],
                ..self.painted(own, veiled.map(|veiled| veiled.opacity).or(self.opacity))
            }
        });
        iter::once(body).chain(copies)
    }

    /// Something without any joint, `surfaces` being the parts of it that play their own movement, once at most each.
    fn painted<'a>(
        &self,
        surfaces: impl Iterator<Item = &'a PartSurface>,
        opacity: Option<f32>,
    ) -> FigurePiece {
        let mut piece = FigurePiece::default();
        for surface in surfaces {
            let Some(movement) = self.movements.get(&surface.held.part) else {
                continue;
            };
            let frame = surface.frame(movement);
            let materials = movement.changed_materials(&self.model.materials, frame);
            piece.materials.extend(materials);
            let vertices = movement.changed_vertices(&self.model.meshes, frame);
            piece.vertices.extend(vertices);
        }
        if let Some(opacity) = opacity {
            piece.materials = self.seen_through(&piece.materials, opacity);
        }
        piece
    }

    /// What replaces the materials of the model when it is seen through, `changed` being those that already differ.
    fn seen_through(&self, changed: &[(usize, Material)], opacity: f32) -> Vec<(usize, Material)> {
        let mut materials: BTreeMap<_, _> = self.model.materials.iter().enumerate().collect();
        materials.extend(changed.iter().map(|(position, material)| (*position, material)));
        let seen = materials.into_iter();
        seen.map(|(position, material)| (position, material.seen_through(opacity)))
            .collect()
    }

    /// Whether each joint is drawn when some parts of the model are.
    fn visible_joints(&self) -> Vec<bool> {
        let joints = self.model.skeleton.joints.iter();
        joints
            .map(|joint| self.visible_parts.get(joint.part).copied().unwrap_or(false))
            .collect()
    }
}

/// Whether each part of a model is drawn when its body holds some of them.
pub fn visible_parts(count: usize, held_parts: &[usize]) -> Vec<bool> {
    let mut visible_parts = vec![false; count];
    for &part in held_parts.iter().chain(&[BODY_PART]) {
        if let Some(visible) = visible_parts.get_mut(part) {
            *visible = true;
        }
    }
    visible_parts
}
