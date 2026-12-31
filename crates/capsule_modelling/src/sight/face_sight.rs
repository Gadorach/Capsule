use capsule_model::polygon::Polygon;
use glam::Vec3;

use crate::mesh::element::{FaceKey, VertexKey};

/// A face as it is placed in the model.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceSight {
    /// The face.
    pub face: FaceKey,
    /// Its middle.
    pub centre: Vec3,
    /// Where it looks, or nothing when it has no area.
    pub normal: Vec3,
    /// Its vertices, with their places.
    corners: Vec<(VertexKey, Vec3)>,
    /// The triangles it is drawn with, by the positions of their corners.
    triangles: Vec<[usize; 3]>,
}

impl FaceSight {
    /// A face, given its corners and the triangles they make.
    #[must_use]
    pub fn new(face: FaceKey, corners: Vec<(VertexKey, Vec3)>, triangles: Vec<[usize; 3]>) -> Self {
        let polygon = Polygon {
            places: corners.iter().map(|(_, place)| *place).collect(),
        };
        Self {
            face,
            centre: polygon.centre(),
            normal: polygon.normal(),
            corners,
            triangles,
        }
    }

    /// The corners of its triangles, three by three.
    pub fn triangle_corners(&self) -> impl Iterator<Item = (VertexKey, Vec3)> {
        let corners = self.triangles.iter().flatten();
        corners.filter_map(|corner| self.corners.get(*corner).copied())
    }
}
