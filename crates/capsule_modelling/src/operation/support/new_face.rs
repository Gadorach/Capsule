use std::collections::BTreeMap;

use capsule_model::polygon::Polygon;
use glam::{Vec2, Vec3};

use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, EditFace, FaceCorner, FaceKey, VertexKey};

/// A face the player asks for between vertices, which takes after the faces it touches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::operation) struct NewFace<'a> {
    /// The faces around each edge.
    pub(in crate::operation) edges: &'a BTreeMap<EdgeKey, Vec<FaceKey>>,
    /// The way it looks when it touches no other face.
    pub(in crate::operation) front: Vec3,
    /// Its surface when it touches no other face.
    pub(in crate::operation) surface: usize,
}

impl NewFace<'_> {
    /// The face that goes through some vertices, one way or the other.
    pub(in crate::operation) fn build(&self, mesh: &EditMesh, vertices: &[VertexKey]) -> EditFace {
        let count = vertices.len();
        let sides = (0..count).map(|side| [vertices[side], vertices[(side + 1) % count]]);
        let around = sides.flat_map(|[first, second]| {
            let faces = self.edges.get(&EdgeKey::new(first, second));
            faces
                .into_iter()
                .flatten()
                .map(move |face| (*face, [first, second]))
        });
        let around: Vec<_> = around.collect();
        let same_way = around.iter().filter(|(face, [first, second])| {
            mesh.faces
                .get(*face)
                .is_some_and(|face| face.goes(*first, *second))
        });
        let same_way = same_way.count();
        let polygon = Polygon {
            places: vertices.iter().map(|vertex| mesh.place(*vertex)).collect(),
        };
        let looks_away = polygon.normal().dot(self.front) < 0.0;
        let is_flipped = if around.is_empty() {
            looks_away
        } else {
            same_way * 2 > around.len()
        };
        let normal = if is_flipped {
            -polygon.normal()
        } else {
            polygon.normal()
        };
        let neighbours: Vec<_> = around
            .iter()
            .filter_map(|(face, _)| mesh.faces.get(*face))
            .collect();
        let images = images(&polygon);
        let corners = vertices.iter().zip(images).map(|(vertex, image)| {
            let near = neighbours
                .iter()
                .find_map(|face| face.corners.get(face.corner_at(*vertex)?));
            let own = || FaceCorner {
                coordinates: image,
                ..FaceCorner::new(*vertex)
            };
            FaceCorner {
                normal,
                ..near.map_or_else(own, |corner| (*corner).clone())
            }
        });
        let mut corners: Vec<_> = corners.collect();
        if is_flipped {
            corners.reverse();
        }
        EditFace {
            surface: neighbours.first().map_or(self.surface, |face| face.surface),
            corners,
        }
    }
}

/// The places of the corners of a face on an image it fills.
fn images(polygon: &Polygon) -> impl Iterator<Item = Vec2> + use<> {
    let flat = polygon.flattened();
    let least = flat.iter().copied().fold(Vec2::INFINITY, Vec2::min);
    let size = flat.iter().copied().fold(Vec2::NEG_INFINITY, Vec2::max) - least;
    let size = size.max(Vec2::splat(f32::MIN_POSITIVE));
    flat.into_iter().map(move |place| (place - least) / size)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::testing::grid;

    #[test]
    fn a_face_takes_after_the_one_it_touches() {
        let (mut mesh, vertices) = grid(2, 1);
        let faces: Vec<_> = mesh.faces.keys().collect();
        let lost = mesh.faces.remove(faces[1]).expect("a face");
        let edges = mesh.edges();
        let new = NewFace {
            edges: &edges,
            front: Vec3::NEG_Z,
            surface: 7,
        };
        let around = [vertices[2], vertices[5], vertices[4], vertices[1]];
        let face = new.build(&mesh, &around);
        assert_eq!(face.surface, lost.surface);
        let face = mesh.add_face(face).expect("a face");
        assert_eq!(mesh.polygon(face).normal(), Vec3::Z);
    }

    #[test]
    fn a_face_alone_looks_at_the_player() {
        let (mut mesh, vertices) = grid(1, 1);
        mesh.faces.clear();
        for front in [Vec3::Z, Vec3::NEG_Z] {
            let new = NewFace {
                edges: &BTreeMap::new(),
                front,
                surface: 3,
            };
            let face = new.build(&mesh, &[vertices[0], vertices[1], vertices[3]]);
            assert_eq!((face.surface, face.corners[0].normal), (3, front));
            let face = mesh.add_face(face).expect("a face");
            assert_eq!(mesh.polygon(face).normal(), front);
        }
    }
}
