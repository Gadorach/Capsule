use std::collections::{BTreeSet, HashMap};

use glam::Affine3A;

use super::attribute_rows::AttributeRows;
use super::corner_rows::CornerRows;
use super::joint_group::JointGroup;
use super::portion::Portion;
use super::written_attribute::WrittenAttribute;
use crate::hsd::ArchiveWriter;
use crate::mesh::decode::{
    INSTRUCTION_TRIANGLES, LIST_BLOCK_SIZE, POLYGON_ATTRIBUTES, POLYGON_CULL_BACK, POLYGON_CULL_FRONT,
    POLYGON_FLAGS, POLYGON_KIND_SHAPED, POLYGON_KIND_WEIGHTED, POLYGON_LIST, POLYGON_LIST_SIZE,
    POLYGON_SHAPES, POLYGON_WEIGHTS, ROWS_PER_MATRIX,
};
use crate::mesh::shape_set::{SET_ATTRIBUTES, SET_CORNER_COUNT, SET_COUNT, SET_LISTS};
use crate::mesh::{CORNERS_PER_TRIANGLE, FaceCulling, Mesh};
use crate::skeleton::Joint;

const POLYGON_SIZE: usize = 0x18;
const SET_SIZE: usize = 0x1c;
/// Says that the places of the forms are whole ones, which are mixed two by two.
const SET_MIXES_FORMS: u16 = 5;

/// Largest difference between the joints and those the surface was made on that is one of the numbers alone.
const SAME_PLACE: f32 = 1.0e-3;

/// A surface to write.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WrittenMesh<'a> {
    /// The surface.
    pub(crate) mesh: &'a Mesh,
    /// Every joint of the model.
    pub(crate) joints: &'a [Joint],
    /// Where each of them is at rest.
    pub(crate) rests: &'a [Affine3A],
    /// Where each of them is in the file.
    pub(crate) places: &'a HashMap<usize, usize>,
}

impl WrittenMesh<'_> {
    /// Writes the surface, and tells where the polygons it needs are.
    pub(crate) fn encode(&self, writer: &mut ArchiveWriter) -> Vec<usize> {
        let is_rigid = self.is_rigid();
        let portions = Portion::all(self.mesh).into_iter();
        portions
            .map(|portion| self.encode_portion(writer, &portion, is_rigid))
            .collect()
    }

    /// The joints that move the surface, unless the one that carries it is the only one.
    pub(crate) fn moving_joints(&self) -> BTreeSet<usize> {
        if self.is_rigid() {
            return BTreeSet::new();
        }
        let groups = self.groups().flat_map(|group| group.0);
        groups.map(|(joint, _)| joint).collect()
    }

    /// Whether the joint that carries the surface is the only one that moves it.
    fn is_rigid(&self) -> bool {
        self.groups().all(|group| group.only() == Some(self.mesh.joint))
    }

    /// The joints that move each vertex.
    fn groups(&self) -> impl Iterator<Item = JointGroup> {
        let vertices = self.mesh.vertices.iter();
        vertices.map(|vertex| JointGroup::of(self.mesh, vertex))
    }

    fn encode_portion(&self, writer: &mut ArchiveWriter, portion: &Portion, is_rigid: bool) -> usize {
        let has_forms = is_rigid && !self.mesh.shapes.forms.is_empty();
        let mut rows = CornerRows::new(self.mesh, has_forms);
        let triangles = self.mesh.indices.as_chunks::<CORNERS_PER_TRIANGLE>().0;
        let corners = triangles[portion.triangles.clone()].as_flattened();
        let mut list = vec![INSTRUCTION_TRIANGLES];
        list.extend((corners.len() as u16).to_be_bytes());
        for corner in corners {
            let vertex = &self.mesh.vertices[*corner as usize];
            let group = JointGroup::of(self.mesh, vertex);
            if !is_rigid {
                let number = portion.groups.iter().position(|own| *own == group);
                list.push((number.unwrap_or_default() * ROWS_PER_MATRIX) as u8);
            }
            list.extend(rows.add(vertex, &self.placement(&group)));
        }
        list.resize(list.len().next_multiple_of(LIST_BLOCK_SIZE), 0);
        let forms = has_forms.then(|| self.encode_forms(writer, corners));
        let matrix = (!is_rigid).then_some(WrittenAttribute::MATRIX);
        let attributes: Vec<_> = matrix.into_iter().chain(rows.write(writer)).collect();
        let attributes = WrittenAttribute::write_all(writer, &attributes);
        let instructions = writer.blocks(&list);
        let groups = (!is_rigid).then(|| {
            let place = |joint: usize| self.places.get(&joint).copied();
            let groups = portion.groups.iter().map(|group| group.write(writer, place));
            let groups: Vec<_> = groups.collect();
            writer.list(&groups)
        });
        let polygon = writer.structure(POLYGON_SIZE);
        writer.point(polygon + POLYGON_ATTRIBUTES, attributes);
        writer.point(polygon + POLYGON_LIST, instructions);
        writer.set(
            polygon + POLYGON_LIST_SIZE,
            ((list.len() / LIST_BLOCK_SIZE) as u16).to_be_bytes(),
        );
        writer.point_to_any(polygon + POLYGON_WEIGHTS, groups);
        writer.point_to_any(polygon + POLYGON_SHAPES, forms);
        let kind = match (is_rigid, has_forms) {
            (false, _) => POLYGON_KIND_WEIGHTED,
            (true, true) => POLYGON_KIND_SHAPED,
            (true, false) => 0,
        };
        let side = match self.mesh.culling {
            FaceCulling::None => 0,
            FaceCulling::Front => POLYGON_CULL_FRONT,
            FaceCulling::Back => POLYGON_CULL_BACK,
        };
        writer.set(polygon + POLYGON_FLAGS, (kind | side).to_be_bytes());
        polygon
    }

    /// What takes a vertex to where the file has it: from its joint, or from the model at rest when several move it.
    fn placement(&self, group: &JointGroup) -> Affine3A {
        let bind = |joint: usize| {
            let joint = self.joints.get(joint);
            joint.map_or(Affine3A::IDENTITY, |joint| joint.inverse_bind)
        };
        if let Some(joint) = group.only() {
            return bind(joint);
        }
        let mut placement = Affine3A::ZERO;
        for (joint, weight) in &group.0 {
            let rest = self.rests.get(*joint).copied().unwrap_or_default();
            let share = f32::from_bits(*weight);
            let moved = rest * bind(*joint);
            placement.matrix3 += moved.matrix3 * share;
            placement.translation += moved.translation * share;
        }
        if placement.abs_diff_eq(Affine3A::IDENTITY, SAME_PLACE) {
            Affine3A::IDENTITY
        } else {
            placement
        }
    }

    /// Writes the places that some corners have in each form.
    fn encode_forms(&self, writer: &mut ArchiveWriter, corners: &[u32]) -> usize {
        let placement = self.placement(&JointGroup::whole(self.mesh.joint));
        let mut positions = AttributeRows::default();
        let forms = self.mesh.shapes.forms.iter().map(|form| {
            let places = corners.iter().map(|corner| {
                let place = form.get(*corner as usize).copied().unwrap_or_default();
                positions.numbers(&placement.transform_point3(place).to_array())
            });
            places.flat_map(u16::to_be_bytes).collect()
        });
        let lists: Vec<Vec<u8>> = forms.collect();
        let lists: Vec<_> = lists.iter().map(|list| writer.blocks(list)).collect();
        let lists_place = writer.list(&lists);
        let positions = WrittenAttribute::positions(Some(positions.write(writer)));
        let attributes = WrittenAttribute::write_all(writer, &[positions]);
        let set = writer.structure(SET_SIZE);
        // The last form is not counted.
        let count = lists.len().saturating_sub(1) as u16;
        writer.set(set, SET_MIXES_FORMS.to_be_bytes());
        writer.set(set + SET_COUNT, count.to_be_bytes());
        writer.set(set + SET_CORNER_COUNT, (corners.len() as u32).to_be_bytes());
        writer.point(set + SET_ATTRIBUTES, attributes);
        writer.point(set + SET_LISTS, lists_place);
        set
    }
}
