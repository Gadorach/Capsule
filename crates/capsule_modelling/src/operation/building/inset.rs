use std::collections::{BTreeMap, BTreeSet};

use capsule_model::polygon::PolygonSample;
use glam::Vec3;

use crate::mesh::EditMesh;
use crate::mesh::element::{FaceCorner, FaceKey, VertexKey};
use crate::mesh::selection::MeshSelection;
use crate::operation::OperationRefusal;
use crate::operation::support::{rim_sides, side_face};

/// Least value of what the ways inside two sides have in common, under which a corner would go very far.
const SHARPEST: f32 = 0.05;

/// Adds a border inside the selected faces.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Inset {
    /// Width of the border.
    pub thickness: f32,
    /// How far what is inside goes towards where it looks.
    pub depth: f32,
    /// Whether each face has a border of its own.
    pub is_each_face: bool,
}

impl Inset {
    /// Adds the border, and selects what is inside it.
    ///
    /// # Errors
    /// Fails when no face is selected.
    pub fn apply(&self, mesh: &mut EditMesh, selection: &mut MeshSelection) -> Result<(), OperationRefusal> {
        if selection.faces.is_empty() {
            return Err(OperationRefusal::NoFace);
        }
        if self.is_each_face {
            for face in &selection.faces {
                self.inset(mesh, &[*face].into());
            }
        } else {
            self.inset(mesh, &selection.faces);
        }
        *selection = MeshSelection::of_faces(mesh, selection.mode(), selection.faces.iter().copied());
        Ok(())
    }

    fn inset(&self, mesh: &mut EditMesh, faces: &BTreeSet<FaceKey>) {
        let rim = rim_sides(mesh, faces);
        let mut ways: BTreeMap<VertexKey, Vec<Vec3>> = BTreeMap::new();
        for side in &rim {
            let [first, second] = side.ends;
            let along = (mesh.place(second) - mesh.place(first)).normalize_or_zero();
            let inside = along.cross(mesh.polygon(side.face).normal());
            for end in side.ends {
                ways.entry(end).or_default().push(inside);
            }
        }
        let mut looks: BTreeMap<VertexKey, Vec3> = BTreeMap::new();
        for key in faces {
            let normal = mesh.polygon(*key).normal();
            for vertex in mesh.faces.get(*key).into_iter().flat_map(|face| face.vertices()) {
                *looks.entry(vertex).or_default() += normal;
            }
        }
        let place = |vertex: VertexKey| {
            let inside = ways.get(&vertex).map_or(Vec3::ZERO, |ways| inside_corner(ways));
            let look = looks
                .get(&vertex)
                .copied()
                .unwrap_or_default()
                .normalize_or_zero();
            mesh.place(vertex) + inside * self.thickness + look * self.depth
        };
        let places: BTreeMap<_, _> = looks.keys().map(|vertex| (*vertex, place(*vertex))).collect();
        let copies: BTreeMap<_, _> = places
            .iter()
            .map(|(vertex, place)| {
                let is_rim = ways.contains_key(vertex);
                let copy = if is_rim {
                    mesh.copy_vertex(*vertex)
                } else {
                    *vertex
                };
                (*vertex, (copy, *place))
            })
            .collect();
        let inner: BTreeMap<FaceKey, Vec<FaceCorner>> = faces
            .iter()
            .map(|key| (*key, inner_corners(mesh, *key, &copies)))
            .collect();
        let sides: Vec<_> = rim
            .iter()
            .map(|side| {
                let face = &mesh.faces[side.face];
                let ends = [side.corner, (side.corner + 1) % face.corners.len()];
                let outer = ends.map(|corner| face.corners[corner].clone());
                side_face(
                    face.surface,
                    outer,
                    ends.map(|corner| inner[&side.face][corner].clone()),
                )
            })
            .collect();
        for (key, corners) in inner {
            if let Some(face) = mesh.faces.get_mut(key) {
                face.corners = corners;
            }
        }
        for (copy, place) in copies.into_values() {
            if let Some(vertex) = mesh.vertices.get_mut(copy) {
                vertex.position = place;
            }
        }
        for side in sides {
            mesh.add_face(side);
        }
    }
}

/// The corners of a face once they are inside, with what the face shows there.
fn inner_corners(
    mesh: &EditMesh,
    key: FaceKey,
    copies: &BTreeMap<VertexKey, (VertexKey, Vec3)>,
) -> Vec<FaceCorner> {
    let Some(face) = mesh.faces.get(key) else {
        return Vec::new();
    };
    let polygon = mesh.polygon(key);
    let corners = face.corners.iter().map(|corner| {
        let (vertex, place) = copies[&corner.vertex];
        if vertex == corner.vertex {
            return corner.clone();
        }
        match PolygonSample::new(&polygon, place) {
            Some(sample) => {
                let shares = sample.shares.into_iter();
                let blend = shares.map(|(corner, share)| (&face.corners[corner], share));
                FaceCorner {
                    normal: corner.normal,
                    ..FaceCorner::blend(vertex, blend)
                }
            }
            None => corner.at(vertex),
        }
    });
    corners.collect()
}

/// How a corner moves for its two sides to go inside by 1.
fn inside_corner(ways: &[Vec3]) -> Vec3 {
    let sum: Vec3 = ways.iter().sum();
    match ways {
        [first, second] => sum / (1.0 + first.dot(*second)).max(SHARPEST),
        _ => sum.normalize_or_zero(),
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::grid;

    fn apply(inset: Inset) -> (EditMesh, MeshSelection) {
        let (mut mesh, _) = grid(2, 1);
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        inset.apply(&mut mesh, &mut selection).expect("a border");
        assert!(mesh.is_sound());
        (mesh, selection)
    }

    #[test]
    fn a_border_has_the_same_width_everywhere() {
        let (mesh, selection) = apply(Inset {
            thickness: 0.25,
            ..Inset::default()
        });
        assert_eq!((mesh.faces.len(), selection.faces.len()), (8, 2));
        let inside: f32 = selection
            .faces
            .iter()
            .map(|face| mesh.polygon(*face).area())
            .sum();
        assert!((inside - 1.5 * 0.5).abs() < 1e-5);
        let whole: Vec3 = mesh
            .faces
            .keys()
            .map(|face| mesh.polygon(face).area_vector())
            .sum();
        assert!(whole.abs_diff_eq(Vec3::Z * 2.0, 1e-5));
    }

    #[test]
    fn the_image_stays_where_it_was() {
        let (mesh, _) = apply(Inset {
            thickness: 0.1,
            ..Inset::default()
        });
        for corner in mesh.faces.values().flat_map(|face| &face.corners) {
            let place = mesh.place(corner.vertex);
            let expected = Vec2::new(place.x / 2.0, place.y);
            assert!(corner.coordinates.abs_diff_eq(expected, 1e-5), "{corner:?}");
        }
    }

    #[test]
    fn each_face_has_its_border_and_its_depth() {
        let (mesh, selection) = apply(Inset {
            thickness: 0.25,
            depth: 0.5,
            is_each_face: true,
        });
        assert_eq!((mesh.faces.len(), selection.vertices.len()), (10, 8));
        assert!(
            selection
                .vertices
                .iter()
                .all(|vertex| mesh.place(*vertex).z == 0.5)
        );
    }
}
