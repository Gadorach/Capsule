use std::ops::Range;

use super::joint_group::JointGroup;
use crate::mesh::{CORNERS_PER_TRIANGLE, Mesh};

/// How many groups of joints the console holds at once.
const GROUPS_PER_POLYGON: usize = 10;
/// How many triangles an instruction draws, whose count of corners has two bytes.
const TRIANGLES_PER_POLYGON: usize = u16::MAX as usize / CORNERS_PER_TRIANGLE;

/// Some triangles of a surface, as many as the console draws at once.
#[derive(Debug, Clone, Default)]
pub(super) struct Portion {
    pub(super) triangles: Range<usize>,
    /// The groups of joints that move them, each one being there once.
    pub(super) groups: Vec<JointGroup>,
}

impl Portion {
    /// The portions of a surface, which are never none.
    pub(super) fn all(mesh: &Mesh) -> Vec<Self> {
        let triangles = mesh.indices.as_chunks::<CORNERS_PER_TRIANGLE>().0;
        let mut portions = Vec::new();
        let mut portion = Self::default();
        for (position, triangle) in triangles.iter().enumerate() {
            let groups = triangle.map(|corner| JointGroup::of(mesh, &mesh.vertices[corner as usize]));
            let mut wider = portion.clone();
            wider.add(&groups);
            let is_full =
                portion.triangles.len() == TRIANGLES_PER_POLYGON || wider.groups.len() > GROUPS_PER_POLYGON;
            if is_full {
                portions.push(portion);
                wider = Self {
                    triangles: position..position,
                    groups: Vec::new(),
                };
                wider.add(&groups);
            }
            portion = wider;
            portion.triangles.end = position + 1;
        }
        portions.push(portion);
        portions
    }

    fn add(&mut self, groups: &[JointGroup]) {
        for group in groups {
            if !self.groups.contains(group) {
                self.groups.push(group.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec3, Vec4};

    use super::*;
    use crate::mesh::{FaceCulling, MeshShapes, Vertex};

    #[test]
    fn a_portion_has_no_more_groups_than_the_console_holds() {
        // Each triangle has a joint of its own.
        let count = (GROUPS_PER_POLYGON + 1) * CORNERS_PER_TRIANGLE;
        let vertices = (0..count).map(|corner| Vertex {
            position: Vec3::ZERO,
            normal: Vec3::Z,
            coordinates: Vec2::ZERO,
            colour: Vec4::ONE,
            joints: [(corner / CORNERS_PER_TRIANGLE) as u16, 0, 0, 0],
            weights: [1.0, 0.0, 0.0, 0.0],
        });
        let mesh = Mesh {
            part: 0,
            joint: 0,
            material: 0,
            culling: FaceCulling::Back,
            vertices: vertices.collect(),
            indices: (0..count as u32).collect(),
            shapes: MeshShapes::default(),
        };
        let portions = Portion::all(&mesh);
        let triangles: Vec<_> = portions.iter().map(|portion| portion.triangles.clone()).collect();
        assert_eq!(
            triangles,
            [0..GROUPS_PER_POLYGON, GROUPS_PER_POLYGON..GROUPS_PER_POLYGON + 1]
        );
        assert_eq!(portions[1].groups, [JointGroup::whole(GROUPS_PER_POLYGON)]);
    }
}
