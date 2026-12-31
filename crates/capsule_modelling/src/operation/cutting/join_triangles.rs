use std::collections::BTreeSet;
use std::f32::consts::FRAC_PI_2;

use capsule_model::polygon::Polygon;

use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, EditFace, FaceCorner, FaceKey};
use crate::mesh::selection::MeshSelection;
use crate::operation::OperationRefusal;

/// Corners of a triangle.
const TRIANGLE: usize = 3;
/// Largest difference between the places of a corner on the image in two faces that can be joined.
const SAME_IMAGE: f32 = 1.0e-4;
/// Largest angle between two triangles that become a single face, in degrees.
const USUAL_ANGLE: f32 = 40.0;

/// Makes faces with four sides of the selected triangles, two by two, the squarest ones first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JoinTriangles {
    /// Largest angle between two triangles that become a single face, in degrees.
    pub angle: f32,
}

impl Default for JoinTriangles {
    fn default() -> Self {
        Self { angle: USUAL_ANGLE }
    }
}

impl JoinTriangles {
    /// Joins the triangles, and selects what they have become.
    ///
    /// # Errors
    /// Fails when no face is selected.
    pub fn apply(self, mesh: &mut EditMesh, selection: &mut MeshSelection) -> Result<(), OperationRefusal> {
        if selection.faces.is_empty() {
            return Err(OperationRefusal::NoFace);
        }
        let mut pairs: Vec<_> = mesh
            .edges()
            .into_iter()
            .filter_map(|(edge, faces)| {
                let [first, second] = faces[..] else {
                    return None;
                };
                let is_free = [first, second].iter().all(|face| selection.faces.contains(face));
                let (score, joined) = is_free
                    .then(|| self.join(mesh, edge, [first, second]))
                    .flatten()?;
                Some((score, [first, second], joined))
            })
            .collect();
        pairs.sort_by(|(first, ..), (second, ..)| first.total_cmp(second));
        let mut used = BTreeSet::new();
        let mut faces = selection.faces.clone();
        for (_, pair, joined) in pairs {
            if pair.iter().any(|face| used.contains(face)) {
                continue;
            }
            used.extend(pair);
            for face in pair {
                mesh.faces.remove(face);
                faces.remove(&face);
            }
            faces.extend(mesh.add_face(joined));
        }
        *selection = MeshSelection::of_faces(mesh, selection.mode(), faces);
        Ok(())
    }

    /// The face two triangles make, with how far it is from a square, or nothing when they do not go together.
    fn join(self, mesh: &EditMesh, edge: EdgeKey, faces: [FaceKey; 2]) -> Option<(f32, EditFace)> {
        let [first, second] = faces.map(|face| mesh.faces.get(face));
        let (first, second) = (first?, second?);
        let are_triangles = [first, second].iter().all(|face| face.corners.len() == TRIANGLE);
        let normals = faces.map(|face| mesh.polygon(face).normal());
        let angle = normals[0].angle_between(normals[1]);
        if !are_triangles
            || first.surface != second.surface
            || angle.is_nan()
            || angle > self.angle.to_radians()
        {
            return None;
        }
        // The first corner is an end of the edge they share, so that the face is cut along it again.
        let start = first.vertices().position(|vertex| !edge.has(vertex))? + 1;
        let [end, across, begin] =
            [start + 1, start + 2, start].map(|corner| &first.corners[corner % TRIANGLE]);
        let far = second.corners.iter().find(|corner| !edge.has(corner.vertex))?;
        let fits = |corner: &FaceCorner| {
            let other = second.corners.iter().find(|other| other.vertex == corner.vertex);
            other.is_some_and(|other| other.coordinates.abs_diff_eq(corner.coordinates, SAME_IMAGE))
        };
        if !fits(begin) || !fits(end) || !second.goes(end.vertex, begin.vertex) {
            return None;
        }
        let corners = [end, across, begin, far].map(FaceCorner::clone);
        let polygon = Polygon {
            places: corners.iter().map(|corner| mesh.place(corner.vertex)).collect(),
        };
        let slants = (0..corners.len()).map(|corner| (polygon.angle(corner) - FRAC_PI_2).abs());
        let is_hollow = is_hollow(&polygon);
        let score = slants.sum::<f32>() + angle;
        (!is_hollow).then(|| {
            let face = EditFace {
                surface: first.surface,
                corners: corners.into(),
            };
            (score, face)
        })
    }
}

/// Whether a corner of a face goes inside it.
fn is_hollow(polygon: &Polygon) -> bool {
    let normal = polygon.normal();
    let count = polygon.places.len();
    let place = |corner: usize| polygon.places[corner % count];
    (0..count).any(|corner| {
        let turn = (place(corner + 2) - place(corner + 1)).cross(place(corner) - place(corner + 1));
        -turn.dot(normal) <= 0.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::{cube, grid};
    use crate::operation::cutting::Triangulate;

    #[test]
    fn triangles_become_the_squares_they_come_from() {
        for mesh in [cube(), grid(3, 2).0] {
            let mut cut = mesh.clone();
            let mut selection = MeshSelection::all(&cut, SelectionMode::Faces);
            Triangulate.apply(&mut cut, &mut selection).expect("triangles");
            JoinTriangles::default()
                .apply(&mut cut, &mut selection)
                .expect("squares");
            assert_eq!(
                (cut.faces.len(), selection.faces.len()),
                (mesh.faces.len(), mesh.faces.len())
            );
            assert!(cut.faces.values().all(|face| face.corners.len() == 4));
            assert!(cut.is_sound());
            let looks = |mesh: &EditMesh| -> Vec<_> {
                let mut looks: Vec<_> = mesh
                    .faces
                    .keys()
                    .map(|face| mesh.polygon(face).normal().to_array())
                    .collect();
                looks.sort_by(|first, second| first.partial_cmp(second).expect("numbers"));
                looks
            };
            assert_eq!(looks(&cut), looks(&mesh));
        }
    }

    #[test]
    fn triangles_with_a_seam_between_them_stay_apart() {
        let (mut mesh, _) = grid(1, 1);
        let mut selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        Triangulate.apply(&mut mesh, &mut selection).expect("triangles");
        let face = *selection.faces.first().expect("a face");
        for corner in &mut mesh.faces[face].corners {
            corner.coordinates.x += 0.5;
        }
        JoinTriangles::default()
            .apply(&mut mesh, &mut selection)
            .expect("nothing");
        assert_eq!(mesh.faces.len(), 2);
    }
}
