use std::collections::{BTreeMap, BTreeSet, HashMap};

use capsule_model::edit::{AddedVertex, SourceVertex, SurfaceEdit, SurfaceSource, VertexShift};
use capsule_model::mesh::{CORNERS_PER_TRIANGLE, Vertex};
use capsule_model::polygon::face_triangles;
use glam::{Vec2, Vec3, Vec4};

use super::opening::edited;
use super::weld_reach::WeldReach;
use crate::mesh::EditMesh;
use crate::mesh::element::{CornerOrigin, EditVertex, FaceCorner};

/// Largest difference that is not a change, as a share of the number it is about.
const STILL: f32 = 4.0e-6;
/// Largest difference between two shares of a joint that is not a change.
const STILL_WEIGHT: f32 = 1.0e-3;

/// What has been changed in a surface, `surface` being its position in the model.
///
/// Faces made of triangles that the file already has are left to it, so that they stay in their order.
#[must_use]
pub fn surface_changes(mesh: &EditMesh, surface: usize, source: &SurfaceSource) -> SurfaceEdit {
    let part = source.meshes.iter().filter(|mesh| mesh.part == source.mesh.part);
    let places = part.flat_map(|mesh| &mesh.vertices).map(|vertex| vertex.position);
    let mut changes = Changes {
        surface: u32::try_from(surface).unwrap_or(u32::MAX),
        source,
        edit: SurfaceEdit::default(),
        copies: BTreeMap::new(),
        added: HashMap::new(),
        reach: WeldReach::of(places),
    };
    let (triangles, _) = source.mesh.indices.as_chunks::<CORNERS_PER_TRIANGLE>();
    let mut left: BTreeMap<[u32; CORNERS_PER_TRIANGLE], Vec<u32>> = BTreeMap::new();
    for (position, triangle) in (0..).zip(triangles) {
        left.entry(from_least(*triangle)).or_default().push(position);
    }
    let mut kept = BTreeSet::new();
    for (key, face) in mesh.faces.iter().filter(|(_, face)| face.surface == surface) {
        let corners = face.corners.iter();
        let corners: Vec<_> = corners
            .map(|corner| changes.vertex(mesh.vertices[corner.vertex], corner))
            .collect();
        let own = face_triangles(&mesh.polygon(key)).into_iter();
        let own = own.map(|triangle| from_least(triangle.map(|corner| corners[corner])));
        let own: Vec<_> = own.collect();
        let mut found = Vec::new();
        for triangle in &own {
            found.extend(left.get_mut(triangle).and_then(Vec::pop));
        }
        if found.len() == own.len() {
            kept.extend(found);
        } else {
            for (triangle, position) in own.iter().zip(found) {
                left.entry(*triangle).or_default().push(position);
            }
            changes.edit.faces.push(corners);
        }
    }
    // The geometry has no face for a triangle whose corners are the same vertex: it is left to the file.
    let reach = changes.reach;
    let is_flat = |triangle: &[u32; CORNERS_PER_TRIANGLE]| {
        let corners = triangle.map(|corner| {
            let vertex = source.mesh.vertices.get(corner as usize);
            vertex.map(|vertex| edited(vertex, source.first_joint))
        });
        let [Some(first), Some(second), Some(third)] = &corners else {
            return false;
        };
        reach.welds(first, second) || reach.welds(second, third) || reach.welds(third, first)
    };
    let left = (0..)
        .zip(triangles)
        .filter(|(position, _)| !kept.contains(position));
    changes.edit.removed = left
        .filter(|(_, triangle)| !is_flat(triangle))
        .map(|(position, _)| position)
        .collect();
    changes.edit
}

/// A triangle from its least corner, going the same way.
fn from_least(mut triangle: [u32; CORNERS_PER_TRIANGLE]) -> [u32; CORNERS_PER_TRIANGLE] {
    let least = (0..CORNERS_PER_TRIANGLE).min_by_key(|corner| triangle[*corner]);
    triangle.rotate_left(least.unwrap_or_default());
    triangle
}

/// What tells an added vertex from the others: its sources with the bits of their shares, and those of its shift.
type AddedName = (Vec<(SourceVertex, u32)>, Vec<u32>);

/// The changes of a surface as they are found.
struct Changes<'a> {
    surface: u32,
    source: &'a SurfaceSource<'a>,
    edit: SurfaceEdit,
    /// What each vertex of the file that is used has become.
    copies: BTreeMap<u32, VertexShift>,
    /// The vertices that have been added.
    added: HashMap<AddedName, u32>,
    /// How far a vertex of the file can have gone to become the same one as another.
    reach: WeldReach,
}

impl Changes<'_> {
    /// The position of the vertex that a corner needs, which is changed or added.
    fn vertex(&mut self, vertex: EditVertex, corner: &FaceCorner) -> u32 {
        let shift = self.shift(vertex, corner);
        if let CornerOrigin::Copy(origin) = corner.origin
            && origin.surface == self.surface
            && *self.copies.entry(origin.vertex).or_insert_with(|| shift.clone()) == shift
        {
            if !shift.is_none() {
                self.edit.moved.insert(origin.vertex, shift);
            }
            return origin.vertex;
        }
        let sources: Vec<_> = corner.origin.shares().collect();
        let names = sources.iter().map(|(source, share)| (*source, share.to_bits()));
        let key = (names.collect(), bits(&shift));
        let next = self.source.mesh.vertices.len() + self.edit.added.len();
        let edit = &mut self.edit;
        *self.added.entry(key).or_insert_with(|| {
            edit.added.push(AddedVertex { sources, shift });
            u32::try_from(next).unwrap_or(u32::MAX)
        })
    }

    /// What a corner has that the vertices it comes from do not give.
    fn shift(&self, vertex: EditVertex, corner: &FaceCorner) -> VertexShift {
        let mut from = Vertex {
            position: Vec3::ZERO,
            normal: Vec3::ZERO,
            coordinates: Vec2::ZERO,
            colour: Vec4::ZERO,
            joints: [0; _],
            weights: [0.0; _],
        };
        let mut weights: BTreeMap<u16, f32> = BTreeMap::new();
        for (source, share) in corner.origin.shares() {
            let mesh = self.source.meshes.get(source.surface as usize);
            let Some(source) = mesh.and_then(|mesh| mesh.vertices.get(source.vertex as usize)) else {
                continue;
            };
            from.position += source.position * share;
            from.normal += source.normal * share;
            from.coordinates += source.coordinates * share;
            from.colour += source.colour * share;
            for (joint, weight) in source.joints.into_iter().zip(source.weights) {
                if weight > 0.0 {
                    let joint = usize::from(joint).saturating_sub(self.source.first_joint);
                    *weights
                        .entry(u16::try_from(joint).unwrap_or(u16::MAX))
                        .or_default() -= weight * share;
                }
            }
        }
        for (joint, weight) in vertex.weights.shares() {
            *weights.entry(joint).or_default() += weight;
        }
        weights.retain(|_, weight| weight.abs() > STILL_WEIGHT);
        let is_still = vertex.position.abs_diff_eq(from.position, self.reach.0);
        VertexShift {
            position: if is_still {
                Vec3::ZERO
            } else {
                difference(vertex.position.to_array(), from.position.to_array()).into()
            },
            normal: difference(corner.normal.to_array(), from.normal.to_array()).into(),
            coordinates: difference(corner.coordinates.to_array(), from.coordinates.to_array()).into(),
            colour: difference(corner.colour.to_array(), from.colour.to_array()).into(),
            weights: weights.into_iter().collect(),
        }
    }
}

/// What goes from some numbers to others, or nothing when they are the same but for their rounding.
fn difference<const N: usize>(to: [f32; N], from: [f32; N]) -> [f32; N] {
    let largest = to.iter().chain(&from).copied().map(f32::abs).fold(0.0, f32::max);
    let mut difference = to;
    for (difference, from) in difference.iter_mut().zip(from) {
        *difference -= from;
    }
    if difference.iter().all(|step| step.abs() <= largest * STILL) {
        return [0.0; N];
    }
    difference
}

/// The bits of every number of a shift.
fn bits(shift: &VertexShift) -> Vec<u32> {
    let numbers = shift.position.to_array().into_iter();
    let numbers = numbers
        .chain(shift.normal.to_array())
        .chain(shift.coordinates.to_array())
        .chain(shift.colour.to_array())
        .map(f32::to_bits);
    let weights = shift.weights.iter();
    let weights = weights.flat_map(|(joint, weight)| [u32::from(*joint), weight.to_bits()]);
    numbers.chain(weights).collect()
}

#[cfg(test)]
mod tests {
    use capsule_model::mesh::{FaceCulling, JOINTS_PER_VERTEX, Mesh, MeshShapes};

    use super::*;
    use crate::mesh::element::VertexWeights;
    use crate::mesh::exchange::OpenedSurface;

    /// Two squares side by side whose middle vertices are there twice, carried by the joint 3.
    fn surface() -> Mesh {
        let place = |vertex: u8| Vec3::new(f32::from(vertex / 2 - vertex / 4), f32::from(vertex % 2), 0.0);
        Mesh {
            part: 0,
            joint: 3,
            material: 0,
            culling: FaceCulling::Back,
            vertices: (0..8)
                .map(|vertex| Vertex {
                    position: place(vertex),
                    normal: Vec3::Z,
                    coordinates: Vec2::splat(f32::from(vertex)),
                    colour: Vec4::ONE,
                    joints: [3; JOINTS_PER_VERTEX],
                    weights: [1.0, 0.0, 0.0, 0.0],
                })
                .collect(),
            indices: vec![0, 1, 3, 0, 3, 2, 4, 5, 7, 4, 7, 6],
            shapes: MeshShapes::default(),
        }
    }

    fn open(mesh: &Mesh, edit: &SurfaceEdit) -> EditMesh {
        let source = source(mesh);
        let opened = OpenedSurface {
            surface: 0,
            source,
            edit,
        };
        EditMesh::open(&[opened]).expect("a geometry")
    }

    const fn source(mesh: &Mesh) -> SurfaceSource<'_> {
        SurfaceSource {
            mesh,
            meshes: std::slice::from_ref(mesh),
            first_joint: 2,
        }
    }

    #[test]
    fn a_geometry_that_has_just_been_opened_has_no_change() {
        let surface = surface();
        let mesh = open(&surface, &SurfaceEdit::default());
        assert_eq!((mesh.vertices.len(), mesh.faces.len()), (6, 4));
        let weights = mesh.vertices.values().map(|vertex| vertex.weights);
        assert!(
            weights
                .into_iter()
                .all(|weights| weights == VertexWeights::whole(1))
        );
        assert_eq!(
            surface_changes(&mesh, 0, &source(&surface)),
            SurfaceEdit::default()
        );
    }

    #[test]
    fn a_vertex_that_moves_moves_every_vertex_of_the_file_at_its_place() {
        let surface = surface();
        let mut mesh = open(&surface, &SurfaceEdit::default());
        let middle = mesh
            .vertices
            .iter()
            .find(|(_, vertex)| vertex.position == Vec3::X);
        let middle = middle.map(|(key, _)| key).expect("the middle");
        mesh.vertices[middle].position += Vec3::Z;
        let edit = surface_changes(&mesh, 0, &source(&surface));
        assert_eq!(edit.moved.keys().copied().collect::<Vec<_>>(), [2, 4]);
        assert!(
            edit.moved
                .values()
                .all(|shift| shift.position == Vec3::Z && shift.normal == Vec3::ZERO)
        );
        assert!(edit.removed.is_empty() && edit.faces.is_empty());
        let again = open(&surface, &edit);
        assert_eq!(surface_changes(&again, 0, &source(&surface)), edit);
    }

    #[test]
    fn what_is_taken_away_and_added_is_found_again() {
        let surface = surface();
        let mut mesh = open(&surface, &SurfaceEdit::default());
        let (first, face) = mesh
            .faces
            .iter()
            .next()
            .map(|(key, face)| (key, face.clone()))
            .expect("a face");
        mesh.faces.remove(first);
        let mut corners = face.corners.clone();
        let blend = [(&face.corners[0], 0.5), (&face.corners[2], 0.5)].into_iter();
        let position = Vec3::new(0.5, 0.5, 2.0);
        let added = mesh.vertices.insert(EditVertex {
            position,
            weights: VertexWeights::whole(1),
        });
        corners.push(FaceCorner::blend(added, blend));
        mesh.add_face(crate::mesh::element::EditFace { surface: 0, corners });
        let edit = surface_changes(&mesh, 0, &source(&surface));
        assert_eq!(edit.removed, [0].into());
        assert_eq!((edit.added.len(), edit.faces.len()), (1, 1));
        assert_eq!(edit.added[0].shift.position, Vec3::Z * 2.0);
        assert_eq!(edit.added[0].sources.len(), 2);
        let applied = edit.apply(&source(&surface)).expect("a surface");
        assert_eq!(applied.indices.len(), 5 * CORNERS_PER_TRIANGLE);
        assert!(applied.vertices.iter().any(|vertex| vertex.position == position));
        let again = open(&surface, &edit);
        assert_eq!(surface_changes(&again, 0, &source(&surface)), edit);
    }

    #[test]
    fn a_square_joined_from_two_triangles_is_still_that_of_the_file() {
        let surface = surface();
        let mut mesh = open(&surface, &SurfaceEdit::default());
        let faces: Vec<_> = mesh.faces.keys().take(2).collect();
        let [first, second] = [0, 1].map(|face| mesh.faces.remove(faces[face]).expect("a face"));
        let corners = [
            first.corners[0].clone(),
            first.corners[1].clone(),
            first.corners[2].clone(),
            second.corners[2].clone(),
        ];
        mesh.add_face(crate::mesh::element::EditFace {
            surface: 0,
            corners: corners.into(),
        });
        assert_eq!(
            surface_changes(&mesh, 0, &source(&surface)),
            SurfaceEdit::default()
        );
    }
}
