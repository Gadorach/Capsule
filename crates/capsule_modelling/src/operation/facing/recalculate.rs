use std::collections::BTreeSet;

use glam::Vec3;

use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, FaceKey};
use crate::mesh::selection::MeshSelection;
use crate::mesh::topology::face_groups;
use crate::operation::OperationRefusal;

/// Faces around an edge that has one on each side.
const PAIR: usize = 2;

/// Makes the selected faces that touch look the same way, outside their shape or inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Recalculate {
    /// Whether they look inside.
    pub is_inside: bool,
}

impl Recalculate {
    /// Turns over the faces that do not look the right way.
    ///
    /// # Errors
    /// Fails when no face is selected.
    pub fn apply(self, mesh: &mut EditMesh, selection: &MeshSelection) -> Result<(), OperationRefusal> {
        if selection.faces.is_empty() {
            return Err(OperationRefusal::NoFace);
        }
        let around = mesh.edges();
        let pairs = |edge| around.get(&edge).is_some_and(|faces| faces.len() == PAIR);
        for group in face_groups(mesh, &selection.faces, pairs) {
            let mut turned = turned(mesh, &group);
            if self.is_wrong(mesh, &group, &turned) {
                turned = group.difference(&turned).copied().collect();
            }
            for face in turned {
                if let Some(face) = mesh.faces.get_mut(face) {
                    face.flip();
                }
            }
        }
        Ok(())
    }

    /// Whether a group looks the wrong way once some of its faces are turned over.
    fn is_wrong(self, mesh: &EditMesh, group: &BTreeSet<FaceKey>, turned: &BTreeSet<FaceKey>) -> bool {
        let polygons = group.iter().map(|face| (face, mesh.polygon(*face)));
        let polygons: Vec<_> = polygons.collect();
        let centre = polygons.iter().map(|(_, polygon)| polygon.centre()).sum::<Vec3>();
        let centre = centre / polygons.len().max(1) as f32;
        let outside: f32 = polygons
            .iter()
            .map(|(face, polygon)| {
                let look = (polygon.centre() - centre).dot(polygon.area_vector());
                if turned.contains(face) { -look } else { look }
            })
            .sum();
        // A sheet has no outside: it looks where most of it did.
        let area: f32 = polygons.iter().map(|(_, polygon)| polygon.area()).sum();
        if outside.abs() <= area.powf(1.5) * f32::EPSILON * polygons.len() as f32 {
            return turned.len() * 2 > group.len();
        }
        (outside < 0.0) != self.is_inside
    }
}

/// The faces of a group to turn over for them all to look the same way as the first one.
fn turned(mesh: &EditMesh, group: &BTreeSet<FaceKey>) -> BTreeSet<FaceKey> {
    let around = mesh.edges();
    let mut known = BTreeSet::new();
    let mut turned = BTreeSet::new();
    let mut reached: Vec<_> = group.first().copied().into_iter().collect();
    known.extend(group.first().copied());
    while let Some(key) = reached.pop() {
        let Some(face) = mesh.faces.get(key) else {
            continue;
        };
        for [first, second] in face.sides() {
            let edge = EdgeKey::new(first, second);
            let Some([one, other]) = around.get(&edge).map(Vec::as_slice) else {
                continue;
            };
            let next = if *one == key { *other } else { *one };
            if !group.contains(&next) || !known.insert(next) {
                continue;
            }
            let goes_along = mesh.faces.get(next).is_some_and(|face| face.goes(first, second));
            if goes_along != turned.contains(&key) {
                turned.insert(next);
            }
            reached.push(next);
        }
    }
    turned
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::{cube, grid};

    #[test]
    fn a_cube_looks_outside_or_inside() {
        let mut mesh = cube();
        let some: Vec<_> = mesh.faces.keys().step_by(2).collect();
        for face in some {
            mesh.faces[face].flip();
        }
        let selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        for (is_inside, way) in [(false, 1.0), (true, -1.0), (false, 1.0)] {
            Recalculate { is_inside }
                .apply(&mut mesh, &selection)
                .expect("faces");
            for (key, face) in &mesh.faces {
                let polygon = mesh.polygon(key);
                assert!(polygon.normal().dot(polygon.centre()) * way > 0.0);
                assert!(face.corners[0].normal.dot(polygon.normal()) > 0.9);
            }
        }
    }

    #[test]
    fn a_sheet_looks_where_most_of_it_did() {
        let (mut mesh, _) = grid(3, 1);
        let first = mesh.faces.keys().next().expect("a face");
        mesh.faces[first].flip();
        let selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        Recalculate::default()
            .apply(&mut mesh, &selection)
            .expect("faces");
        assert!(
            mesh.faces
                .keys()
                .all(|face| mesh.polygon(face).normal() == Vec3::Z)
        );
    }
}
