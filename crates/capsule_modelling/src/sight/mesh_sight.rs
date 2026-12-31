use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use capsule_model::polygon::face_triangles;
use glam::{Affine3A, FloatExt as _, Vec2, Vec3};
use parry3d::math::Vector;
use parry3d::query::Ray;
use parry3d::shape::{CompositeShapeRef, TriMesh};

use super::{EdgeSight, FaceSight, SightArea};
use crate::mesh::EditMesh;
use crate::mesh::element::{FaceKey, VertexKey};
use crate::mesh::selection::{MeshElement, SelectionMode};
use crate::view::{SightRay, ViewSpace};

/// How far behind a face something can be and still be seen, so that it is not hidden by its own faces, in points.
const GAP: f32 = 3.0;
/// Sine of the angle between a face and the way it is looked at under which nothing of it is seen.
const EDGE_ON: f32 = 1.0e-3;
/// Distance to the mouse under which two things are as close to it, in points.
const SAME_DISTANCE: f32 = 0.5;

/// The geometry the player works on, as it is placed in the model.
#[derive(Clone, Default)]
pub struct MeshSight {
    /// The vertices that are seen.
    pub vertices: BTreeMap<VertexKey, Vec3>,
    /// The edges that are seen.
    pub edges: Vec<EdgeSight>,
    /// The faces that are seen.
    pub faces: Vec<FaceSight>,
    /// The face of each triangle.
    triangles: Vec<FaceKey>,
    /// What hides what is behind it.
    solid: Option<TriMesh>,
}

impl std::fmt::Debug for MeshSight {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MeshSight")
            .field("vertices", &self.vertices.len())
            .field("edges", &self.edges.len())
            .field("faces", &self.faces.len())
            .finish_non_exhaustive()
    }
}

impl MeshSight {
    /// Places the geometry of a part, without the surfaces that are not seen.
    #[must_use]
    pub fn new(mesh: &EditMesh, placement: Affine3A, is_seen: impl Fn(usize) -> bool) -> Self {
        let place = |vertex: VertexKey| placement.transform_point3(mesh.place(vertex));
        let seen = |face: &FaceKey| mesh.faces.get(*face).is_some_and(|face| is_seen(face.surface));
        let edges = mesh.edges().into_iter();
        let edges: Vec<_> = edges
            .filter(|(_, faces)| faces.is_empty() || faces.iter().any(seen))
            .map(|(edge, _)| EdgeSight {
                edge,
                ends: edge.ends().map(place),
            })
            .collect();
        let mut vertices: BTreeMap<_, _> = edges
            .iter()
            .flat_map(|edge| edge.edge.ends().into_iter().zip(edge.ends))
            .collect();
        let mut faces = Vec::new();
        let (mut triangles, mut places, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        for (key, face) in mesh.faces.iter().filter(|(_, face)| is_seen(face.surface)) {
            let corners: Vec<_> = face.vertices().map(|vertex| (vertex, place(vertex))).collect();
            let first = places.len();
            let cut = face_triangles(&mesh.polygon(key));
            for triangle in &cut {
                triangles.push(key);
                indices.push(triangle.map(|corner| u32::try_from(first + corner).unwrap_or(u32::MAX)));
            }
            places.extend(
                corners
                    .iter()
                    .map(|(_, place)| Vector::from_array(place.to_array())),
            );
            faces.push(FaceSight::new(key, corners, cut));
        }
        let used = mesh.faces.values().flat_map(|face| face.vertices());
        let used: BTreeSet<_> = used.collect();
        let alone = mesh.vertices.keys().filter(|vertex| !used.contains(vertex));
        vertices.extend(alone.map(|vertex| (vertex, place(vertex))));
        Self {
            vertices,
            edges,
            faces,
            triangles,
            solid: TriMesh::new(places, indices).ok(),
        }
    }

    /// What a mode can select under the mouse, or close to it for what has no area.
    ///
    /// `sees_through` is whether what is behind other faces can be taken too.
    #[must_use]
    pub fn nearest(
        &self,
        mode: SelectionMode,
        space: &ViewSpace,
        area: &SightArea,
        sees_through: bool,
    ) -> Option<MeshElement> {
        let SightArea { centre, reach } = *area;
        let seen = |place: Vec3| sees_through || self.sees(space, place);
        match mode {
            SelectionMode::Vertices => {
                let vertices = self.vertices.iter().filter_map(|(vertex, place)| {
                    let on_screen = space.place(*place)?;
                    let distance = on_screen.position.distance(centre);
                    (distance <= reach).then_some((distance, on_screen.depth, *vertex, *place))
                });
                let vertices = vertices.filter(|(.., place)| seen(*place));
                let nearest =
                    vertices.min_by(|first, second| order([first.0, first.1], [second.0, second.1]));
                nearest.map(|(.., vertex, _)| MeshElement::Vertex(vertex))
            }
            SelectionMode::Edges => {
                let edges = self.edges.iter().filter_map(|edge| {
                    let [first, last] = edge.ends.map(|end| space.place(end));
                    let (first, last) = (first?, last?);
                    let (start, end) = (first.position, last.position);
                    let along = (centre - start).dot(end - start) / start.distance_squared(end);
                    let along = if along.is_finite() {
                        along.clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let distance = start.lerp(end, along).distance(centre);
                    let depth = first.depth.lerp(last.depth, along);
                    let place = edge.ends[0].lerp(edge.ends[1], along);
                    (distance <= reach).then_some((distance, depth, edge.edge, place))
                });
                let edges = edges.filter(|(.., place)| seen(*place));
                let nearest = edges.min_by(|first, second| order([first.0, first.1], [second.0, second.1]));
                nearest.map(|(.., edge, _)| MeshElement::Edge(edge))
            }
            SelectionMode::Faces => {
                let (triangle, _) = self.hit(&space.ray(centre), f32::MAX)?;
                self.triangles.get(triangle).copied().map(MeshElement::Face)
            }
        }
    }

    /// Everything a mode can select inside a rectangle of the screen, edges being inside with both of their ends.
    #[must_use]
    pub fn inside(
        &self,
        mode: SelectionMode,
        space: &ViewSpace,
        [least, greatest]: [Vec2; 2],
        sees_through: bool,
    ) -> Vec<MeshElement> {
        let is_inside = |place: &Vec3| {
            let position = space.place(*place).map(|place| place.position);
            position.is_some_and(|position| position.cmpge(least).all() && position.cmple(greatest).all())
        };
        let found: Vec<_> = match mode {
            SelectionMode::Vertices => {
                let vertices = self.vertices.iter().filter(|(_, place)| is_inside(place));
                vertices
                    .map(|(vertex, place)| (MeshElement::Vertex(*vertex), *place))
                    .collect()
            }
            SelectionMode::Edges => {
                let edges = self.edges.iter().filter(|edge| edge.ends.iter().all(is_inside));
                edges
                    .map(|edge| (MeshElement::Edge(edge.edge), edge.ends[0].midpoint(edge.ends[1])))
                    .collect()
            }
            SelectionMode::Faces => {
                let is_edge_on = |face: &FaceSight| {
                    let ray = space.place(face.centre).map(|place| space.ray(place.position));
                    ray.is_none_or(|ray| ray.direction.dot(face.normal).abs() < EDGE_ON)
                };
                let faces = self.faces.iter().filter(|face| is_inside(&face.centre));
                let faces = faces.filter(|face| sees_through || !is_edge_on(face));
                faces
                    .map(|face| (MeshElement::Face(face.face), face.centre))
                    .collect()
            }
        };
        if sees_through {
            return found.into_iter().map(|(element, _)| element).collect();
        }
        foremost(
            space,
            found.into_iter().filter(|(_, place)| self.sees(space, *place)),
        )
    }

    /// Whether no face is before a place.
    #[must_use]
    pub fn sees(&self, space: &ViewSpace, place: Vec3) -> bool {
        let Some(position) = space.place(place) else {
            return false;
        };
        let ray = space.ray(position.position);
        let distance = ray.origin.distance(place) - space.point_length(place) * GAP;
        self.hit(&ray, distance).is_none()
    }

    /// The first triangle a ray goes through, with its distance.
    fn hit(&self, ray: &SightRay, farthest: f32) -> Option<(usize, f32)> {
        let vector = |place: Vec3| Vector::from_array(place.to_array());
        let ray = Ray::new(vector(ray.origin), vector(ray.direction));
        let solid = CompositeShapeRef(self.solid.as_ref()?);
        let (triangle, distance) = solid.cast_local_ray(&ray, farthest, false)?;
        Some((triangle as usize, distance))
    }
}

/// Leaves what is right behind something else of the same kind, which no face has to hide.
fn foremost(space: &ViewSpace, found: impl Iterator<Item = (MeshElement, Vec3)>) -> Vec<MeshElement> {
    let found: Vec<_> = found
        .filter_map(|(element, place)| {
            let position = space.place(place)?.position;
            let cell = (position / SAME_DISTANCE).round().as_ivec2().to_array();
            let distance = space.ray(position).origin.distance(place);
            Some((element, cell, distance, space.point_length(place) * GAP))
        })
        .collect();
    let mut nearest: BTreeMap<[i32; 2], f32> = BTreeMap::new();
    for (_, cell, distance, _) in &found {
        let own = nearest.entry(*cell).or_insert(*distance);
        *own = own.min(*distance);
    }
    let seen = found.into_iter().filter(|(_, cell, distance, gap)| {
        nearest.get(cell).is_none_or(|nearest| *distance <= nearest + gap)
    });
    seen.map(|(element, ..)| element).collect()
}

/// Puts what is closest to the mouse first, then what is closest to the camera.
///
/// Each is given by its distance to the mouse, in points, and by its depth.
fn order([near, depth]: [f32; 2], [other_near, other_depth]: [f32; 2]) -> Ordering {
    let steps = |distance: f32| (distance / SAME_DISTANCE).round();
    steps(near)
        .total_cmp(&steps(other_near))
        .then(other_depth.total_cmp(&depth))
        .then(near.total_cmp(&other_near))
}

#[cfg(test)]
mod tests {
    use glam::Mat4;

    use super::*;
    use crate::mesh::testing::cube;

    /// A flat view of 200 by 200 points that looks at the origin from Z, with 50 points for a length of 1.
    fn space() -> ViewSpace {
        let matrix = Mat4::from_translation(Vec3::Z * 0.5) * Mat4::from_scale(Vec3::new(0.5, 0.5, 0.05));
        ViewSpace::new(matrix, Vec2::ZERO, Vec2::splat(200.0))
    }

    fn area(centre: Vec2) -> SightArea {
        SightArea { centre, reach: 8.0 }
    }

    #[test]
    fn only_what_is_before_is_taken() {
        let mesh = cube();
        let sight = MeshSight::new(&mesh, Affine3A::IDENTITY, |_| true);
        let corner = sight.nearest(
            SelectionMode::Vertices,
            &space(),
            &area(Vec2::new(152.0, 49.0)),
            false,
        );
        let Some(MeshElement::Vertex(corner)) = corner else {
            panic!("no vertex");
        };
        assert_eq!(mesh.place(corner), Vec3::ONE);
        let whole = [Vec2::ZERO, Vec2::splat(200.0)];
        let count = |mode, sees_through| sight.inside(mode, &space(), whole, sees_through).len();
        assert_eq!(
            [
                count(SelectionMode::Vertices, false),
                count(SelectionMode::Vertices, true)
            ],
            [4, 8]
        );
        assert_eq!(
            [
                count(SelectionMode::Faces, false),
                count(SelectionMode::Faces, true)
            ],
            [1, 6]
        );
        assert_eq!(count(SelectionMode::Edges, true), 12);
    }

    #[test]
    fn an_edge_is_taken_anywhere_along_it() {
        let mesh = cube();
        let sight = MeshSight::new(&mesh, Affine3A::IDENTITY, |_| true);
        let edge = sight.nearest(
            SelectionMode::Edges,
            &space(),
            &area(Vec2::new(120.0, 53.0)),
            false,
        );
        let Some(MeshElement::Edge(edge)) = edge else {
            panic!("no edge");
        };
        assert!(
            edge.ends()
                .iter()
                .all(|end| mesh.place(*end).y == 1.0 && mesh.place(*end).z == 1.0)
        );
        let nothing = sight.nearest(SelectionMode::Edges, &space(), &area(Vec2::splat(100.0)), false);
        assert_eq!(nothing, None);
    }

    #[test]
    fn a_face_is_taken_where_it_is_placed() {
        let mesh = cube();
        let placement = Affine3A::from_translation(Vec3::X);
        let sight = MeshSight::new(&mesh, placement, |_| true);
        let at = |x: f32| sight.nearest(SelectionMode::Faces, &space(), &area(Vec2::new(x, 100.0)), false);
        assert_eq!(at(60.0), None);
        let Some(MeshElement::Face(face)) = at(190.0) else {
            panic!("no face");
        };
        assert_eq!(mesh.polygon(face).normal(), Vec3::Z);
        let hidden = MeshSight::new(&mesh, placement, |_| false);
        assert!(hidden.vertices.is_empty() && hidden.edges.is_empty() && hidden.faces.is_empty());
    }
}
