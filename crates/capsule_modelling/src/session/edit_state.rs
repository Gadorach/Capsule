use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_model::edit::SurfaceEditError;
use capsule_model::skeleton::Attachment;
use glam::{Affine3A, Vec3};

use super::{EditMode, MeshWork};
use crate::document::{DocumentMovement, ModelDocument, ModelPose, PoseMoment};
use crate::mesh::EditMesh;
use crate::movement::KeySelection;
use crate::outline::{NodeSelection, OutlineNode};

/// A model being edited, with what is selected in it.
#[derive(Debug, Clone, Default)]
pub struct EditState {
    /// The model.
    pub document: ModelDocument,
    /// What is chosen in its tree.
    pub nodes: NodeSelection,
    /// What the player works on.
    pub mode: EditMode,
    /// The parts the body holds.
    pub held: Arc<[Attachment]>,
    /// The movement that is played, if any is.
    pub movement: Option<usize>,
    /// The frame it is at.
    pub frame: f32,
    /// The keys of it that are chosen.
    pub keys: KeySelection,
}

impl EditState {
    /// The geometry the player works on, with what is selected in it.
    #[must_use]
    pub fn mesh(&self) -> Option<(&MeshWork, &EditMesh)> {
        let EditMode::Mesh(work) = &self.mode else {
            return None;
        };
        let geometry = self.document.parts.get(work.part)?.geometry.as_deref()?;
        Some((work, geometry))
    }

    /// The middle of what is selected, in the whole model at rest, or at the moment of the movement for joints.
    #[must_use]
    pub fn pivot(&self) -> Option<Vec3> {
        if let Some((work, mesh)) = self.mesh() {
            let placement = self.placement(work.part);
            let vertices = work.selection.vertices.iter();
            return middle(vertices.map(|vertex| placement.transform_point3(mesh.place(*vertex))));
        }
        if self.is_on_joints() {
            let joints = self.nodes.joints().filter_map(|(part, joint)| {
                let place = self.joint_place(part, joint)?;
                Some(place.translation.into())
            });
            return middle(joints);
        }
        let surfaces = self.nodes.surfaces(&self.document);
        let mut placements = BTreeMap::new();
        let mut places = Vec::new();
        for position in surfaces {
            let surface = self.document.surfaces.get(position)?;
            let placement = *placements
                .entry(surface.part)
                .or_insert_with(|| self.placement(surface.part));
            let mesh = self.document.mesh(position).ok()?;
            let vertices = mesh.vertices.iter();
            places.extend(vertices.map(|vertex| placement.transform_point3(vertex.position)));
        }
        middle(places.into_iter())
    }

    /// Whether what is chosen last is a joint, so that what is done to what is chosen is done to the joints.
    #[must_use]
    pub fn is_on_joints(&self) -> bool {
        self.mode == EditMode::Objects && matches!(self.nodes.active(), Some(OutlineNode::Joint { .. }))
    }

    /// The movement that is played, with its position, the geometry being changed as it is at rest.
    #[must_use]
    pub fn played(&self) -> Option<(usize, &DocumentMovement)> {
        let position = self.movement.filter(|_| self.mode == EditMode::Objects)?;
        let movement = self.document.movements.get(position)?;
        (!movement.is_removed).then_some((position, movement))
    }

    /// The model at the moment of the movement.
    #[must_use]
    pub fn pose(&self) -> ModelPose {
        let moment = PoseMoment {
            movement: self.played().map(|(movement, _)| (movement, self.frame)),
            held: &self.held,
        };
        ModelPose::new(&self.document, &moment)
    }

    /// Where a joint is in the whole model at the moment of the movement.
    #[must_use]
    pub fn joint_place(&self, part: usize, joint: usize) -> Option<Affine3A> {
        let pose = self.pose();
        pose.parts.get(part)?.joints.get(joint).copied()
    }

    /// The model at rest, with what its body holds.
    fn rest_pose(&self) -> ModelPose {
        let moment = PoseMoment {
            held: &self.held,
            ..PoseMoment::default()
        };
        ModelPose::new(&self.document, &moment)
    }

    /// Goes from the places of a part to those of the whole model, at rest.
    #[must_use]
    pub fn placement(&self, part: usize) -> Affine3A {
        let pose = self.rest_pose();
        let place = pose.parts.get(part).and_then(|pose| pose.joints.first());
        let rest = self.document.parts.get(part).and_then(|part| part.joints.first());
        let placement = place
            .zip(rest)
            .map(|(place, rest)| *place * rest.joint.inverse_bind);
        placement.unwrap_or(Affine3A::IDENTITY)
    }

    /// Changes the geometry of a part, which stays as it was when the change fails.
    ///
    /// # Errors
    /// Fails as the change does, or when the geometry does not fit the file of the model.
    pub(super) fn change_geometry<E: From<SurfaceEditError>>(
        &mut self,
        part: usize,
        change: impl FnOnce(&mut EditMesh) -> Result<(), E>,
    ) -> Result<(), E> {
        let geometry = self.document.geometry(part)?;
        let mut mesh = EditMesh::clone(&geometry);
        change(&mut mesh)?;
        self.document.keep_geometry(part, Arc::new(mesh));
        Ok(())
    }
}

/// The middle of some places.
fn middle(places: impl Iterator<Item = Vec3>) -> Option<Vec3> {
    let (sum, count) = places.fold((Vec3::ZERO, 0_u32), |(sum, count), place| {
        (sum + place, count + 1)
    });
    (count > 0).then(|| sum / count as f32)
}
