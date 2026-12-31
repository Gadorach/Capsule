use std::collections::BTreeSet;

use capsule_model::edit::SourceVertex;
use capsule_model::mesh::{CORNERS_PER_TRIANGLE, Mesh, Vertex};
use glam::{Vec3, Vec4};
use slotmap::SlotMap;

use super::place_grid::PlaceGrid;
use super::unseen_corners::UnseenCorners;
use crate::mesh::EditMesh;
use crate::mesh::element::{CornerOrigin, EditFace, EditVertex, FaceCorner, VertexKey, VertexWeights};
use crate::mesh::exchange::WeldReach;

/// Largest distance between a vertex and what a modelling program has made of it, as a share of the size of its part.
const REACH: f32 = 2.0e-5;
/// Largest difference between two places on an image that are the same one.
const SAME_COORDINATES: f32 = 1.0e-4;
/// Largest difference between two directions that are the same one, which the modelling programs round.
const SAME_NORMAL: f32 = 0.02;
/// Largest difference between two colours, or two shares of a joint, that are the same one.
const SAME_SHARE: f32 = 0.01;

/// Finds what a modelling program has left as it was in a surface of the file of a model.
#[derive(Debug)]
pub(super) struct SurfaceFinder<'a> {
    surface: u32,
    mesh: &'a Mesh,
    first_joint: u16,
    /// Where its vertices are.
    vertices: PlaceGrid,
    /// Largest distance between a vertex and what a modelling program has made of it.
    reach: f32,
    /// How close the vertices of the part that are the same one are.
    weld: WeldReach,
    /// Where the middles of its triangles are.
    middles: PlaceGrid,
    /// The triangles that have been found.
    found: BTreeSet<u32>,
}

impl<'a> SurfaceFinder<'a> {
    /// Looks in a surface whose part has a size and starts with a joint of the model.
    pub(super) fn new(surface: usize, mesh: &'a Mesh, first_joint: usize, size: f32) -> Self {
        let places = mesh.vertices.iter().map(|vertex| vertex.position);
        let reach = (size * REACH).max(f32::MIN_POSITIVE);
        let place = |corner: u32| mesh.vertices.get(corner as usize).map(|vertex| vertex.position);
        let triangles = mesh.indices.as_chunks::<CORNERS_PER_TRIANGLE>().0.iter();
        let middles =
            triangles.map(|triangle| middle(triangle.map(|corner| place(corner).unwrap_or_default())));
        Self {
            surface: u32::try_from(surface).unwrap_or(u32::MAX),
            mesh,
            first_joint: u16::try_from(first_joint).unwrap_or(u16::MAX),
            vertices: PlaceGrid::new(reach, places),
            reach,
            weld: WeldReach::of_size(size),
            middles: PlaceGrid::new(reach, middles),
            found: BTreeSet::new(),
        }
    }

    /// Makes the corners of a face and its vertices those of the file again, wherever it has some at the same places.
    ///
    /// What the modelling program has only rounded is then exact again, and nothing of the file has to be written.
    pub(super) fn restore(&mut self, vertices: &mut SlotMap<VertexKey, EditVertex>, face: &mut EditFace) {
        let triangle = self.triangle(vertices, face);
        self.found.extend(triangle.map(|(position, _)| position));
        for (place, corner) in face.corners.iter_mut().enumerate() {
            corner.origin = CornerOrigin::Own;
            let Some(vertex) = vertices.get_mut(corner.vertex) else {
                continue;
            };
            let source = triangle.map(|(_, corners)| corners[place % CORNERS_PER_TRIANGLE]);
            if let Some(source) = source.or_else(|| self.nearest(vertex, corner)) {
                self.settle(source, vertex, corner);
            }
        }
    }

    /// Puts back the triangles that show nothing, which the modelling programs do not get, where their corners still are.
    pub(super) fn add_unseen(&self, geometry: &mut EditMesh) {
        let surface = self.surface as usize;
        let own = geometry.faces.values().filter(|face| face.surface == surface);
        let corners = own.flat_map(|face| &face.corners);
        let kept = corners.filter(|corner| matches!(corner.origin, CornerOrigin::Copy(_)));
        let kept = kept.map(|corner| corner.vertex).collect();
        let triangles = self.mesh.indices.as_chunks::<CORNERS_PER_TRIANGLE>().0;
        let (seen, unseen): (Vec<_>, Vec<_>) = (0..)
            .zip(triangles)
            .partition(|(_, triangle)| self.mesh.has_area(triangle));
        let vertex = |position: u32| {
            let source = self.vertex(position);
            EditVertex {
                position: source.position,
                weights: self.weights(source),
            }
        };
        let seen = seen.into_iter().flat_map(|(_, triangle)| triangle);
        let sent = seen.map(|corner| vertex(*corner)).collect();
        let mut places = UnseenCorners::new(geometry, kept, sent, self.weld);
        for (position, triangle) in unseen {
            if self.found.contains(&position) {
                continue;
            }
            let corners = triangle.map(|position| {
                let source = self.vertex(position);
                Some(FaceCorner {
                    vertex: places.vertex(geometry, vertex(position))?,
                    normal: source.normal,
                    coordinates: source.coordinates,
                    colour: source.colour,
                    origin: self.origin(position),
                })
            });
            if let [Some(first), Some(second), Some(third)] = corners {
                geometry.add_face(EditFace {
                    surface,
                    corners: vec![first, second, third],
                });
            }
        }
    }

    /// The triangle of the file that a face is, with the vertex that each of its corners is.
    ///
    /// The file can have several vertices at the same place, so that the corners alone do not tell it.
    fn triangle(
        &self,
        vertices: &SlotMap<VertexKey, EditVertex>,
        face: &EditFace,
    ) -> Option<(u32, [u32; CORNERS_PER_TRIANGLE])> {
        let corners: &[FaceCorner; CORNERS_PER_TRIANGLE] = face.corners.as_slice().try_into().ok()?;
        let places = corners.each_ref().map(|corner| vertices.get(corner.vertex));
        let [Some(first), Some(second), Some(third)] = places else {
            return None;
        };
        let places = [first, second, third].map(|vertex| vertex.position);
        let triangles = self.mesh.indices.as_chunks::<CORNERS_PER_TRIANGLE>().0;
        let around = self.middles.at(middle(places));
        let around = around.filter(|position| !self.found.contains(position));
        let turned = around.flat_map(|position| {
            (0..CORNERS_PER_TRIANGLE).map(move |turn| {
                let mut triangle = triangles[position as usize];
                triangle.rotate_left(turn);
                (position, triangle)
            })
        });
        let same = turned.filter(|(_, triangle)| {
            let mut pairs = triangle.iter().zip(places);
            pairs.all(|(own, place)| self.vertices.is_same(self.vertex(*own).position, place))
        });
        let distance = |triangle: &[u32; CORNERS_PER_TRIANGLE]| -> f32 {
            let pairs = triangle.iter().zip(places).zip(corners);
            pairs
                .map(|((own, place), corner)| self.distance(*own, place, corner))
                .sum()
        };
        same.min_by(|(_, first), (_, second)| distance(first).total_cmp(&distance(second)))
    }

    /// The vertex of the file that a corner is the most like among those of its place.
    fn nearest(&self, vertex: &EditVertex, corner: &FaceCorner) -> Option<u32> {
        let near = self.vertices.at(vertex.position);
        near.min_by(|first, second| {
            let [first, second] = [first, second].map(|own| self.distance(*own, vertex.position, corner));
            first.total_cmp(&second)
        })
    }

    /// How much a corner that is somewhere has changed since it was a vertex of the file.
    fn distance(&self, position: u32, place: Vec3, corner: &FaceCorner) -> f32 {
        let source = self.vertex(position);
        // The place only counts between vertices that are alike in all else.
        source.coordinates.distance(corner.coordinates)
            + source.normal.distance(corner.normal)
            + source.position.distance(place) / self.reach * SAME_COORDINATES
    }

    fn vertex(&self, position: u32) -> &'a Vertex {
        &self.mesh.vertices[position as usize]
    }

    fn origin(&self, position: u32) -> CornerOrigin {
        CornerOrigin::Copy(SourceVertex {
            surface: self.surface,
            vertex: position,
        })
    }

    /// The shares of the joints of the part in a vertex of the file.
    fn weights(&self, source: &Vertex) -> VertexWeights {
        VertexWeights::from_stored(source.joints, source.weights)
            .moved(|joint| joint.saturating_sub(self.first_joint))
    }

    /// Makes a corner one of the vertices of the file, keeping what is not the same.
    ///
    /// A program that drops the colours gives white corners, which keep the colour of the file.
    fn settle(&self, position: u32, vertex: &mut EditVertex, corner: &mut FaceCorner) {
        let source = self.vertex(position);
        corner.origin = self.origin(position);
        vertex.position = source.position;
        let weights = self.weights(source);
        let shares = weights.shares().chain(vertex.weights.shares());
        let mut shares = shares.map(|(joint, _)| weights.of_joint(joint) - vertex.weights.of_joint(joint));
        if shares.all(|difference| difference.abs() <= SAME_SHARE) {
            vertex.weights = weights;
        }
        if corner.normal.abs_diff_eq(source.normal, SAME_NORMAL) {
            corner.normal = source.normal;
        }
        if corner
            .coordinates
            .abs_diff_eq(source.coordinates, SAME_COORDINATES)
        {
            corner.coordinates = source.coordinates;
        }
        if corner.colour == Vec4::ONE || corner.colour.abs_diff_eq(source.colour, SAME_SHARE) {
            corner.colour = source.colour;
        }
    }
}

fn middle(places: [Vec3; CORNERS_PER_TRIANGLE]) -> Vec3 {
    places.iter().sum::<Vec3>() / CORNERS_PER_TRIANGLE as f32
}

#[cfg(test)]
mod tests {
    use capsule_model::mesh::{FaceCulling, MeshShapes};
    use glam::Vec2;

    use super::*;

    #[test]
    fn a_triangle_is_found_among_vertices_that_are_at_the_same_places() {
        let vertex = |position: Vec3, coordinates: f32| Vertex {
            position,
            normal: Vec3::Z,
            coordinates: Vec2::splat(coordinates),
            colour: Vec4::ONE,
            joints: [2, 0, 0, 0],
            weights: [1.0, 0.0, 0.0, 0.0],
        };
        let places = [Vec3::ZERO, Vec3::X, Vec3::Y];
        // The same triangle is there twice, with other vertices that are alike.
        let mesh = Mesh {
            part: 0,
            joint: 2,
            material: 0,
            culling: FaceCulling::Back,
            vertices: [0.0, 0.0, 0.5]
                .into_iter()
                .flat_map(|coordinates| places.map(|place| vertex(place, coordinates)))
                .collect(),
            indices: (0..9).collect(),
            shapes: MeshShapes::default(),
        };
        let mut finder = SurfaceFinder::new(4, &mesh, 2, 1.0);
        let mut vertices = SlotMap::with_key();
        // The program starts with another corner, and rounds.
        let keys = [Vec3::X * 1.00001, Vec3::Y, Vec3::ZERO].map(|position| {
            vertices.insert(EditVertex {
                position,
                weights: VertexWeights::whole(0),
            })
        });
        let mut sources = |coordinates: f32| {
            let mut face = EditFace {
                surface: 4,
                corners: keys
                    .map(|vertex| FaceCorner {
                        vertex,
                        normal: Vec3::Z,
                        coordinates: Vec2::splat(coordinates),
                        colour: Vec4::ONE,
                        origin: CornerOrigin::Own,
                    })
                    .to_vec(),
            };
            finder.restore(&mut vertices, &mut face);
            let origins = face.corners.into_iter().map(|corner| match corner.origin {
                CornerOrigin::Copy(source) => Some(source.vertex),
                _ => None,
            });
            origins.collect::<Vec<_>>()
        };
        assert_eq!(sources(0.5), [Some(7), Some(8), Some(6)]);
        let [first, second] = [sources(0.0), sources(0.0)];
        assert_ne!(first, second);
        assert!(
            [first, second]
                .concat()
                .iter()
                .all(|source| source.is_some_and(|own| own < 6))
        );
        // A face more than the file has is made of its vertices.
        assert!(sources(0.0).iter().all(Option::is_some));
        assert_eq!(vertices[keys[0]].position, Vec3::X);
    }
}
