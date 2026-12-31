use std::collections::{BTreeMap, BTreeSet};

use glam::{Mat3, Quat, Vec2, Vec3};

use super::ProjectionKind;
use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, FaceKey};
use crate::mesh::selection::MeshSelection;
use crate::mesh::topology::face_groups;
use crate::operation::OperationRefusal;

/// Space left between two pieces of the image, as a share of its size.
const GAP: f32 = 0.01;
/// Tries at finding how wide the pieces are laid out, each one making the sheet a bit larger.
const LAYOUTS: usize = 40;
const LAYOUT_GROWTH: f32 = 1.05;

/// The places of the corners of faces on a plane.
type Piece = Vec<((FaceKey, usize), Vec2)>;

/// Puts the image on the selected faces again.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectImage {
    /// How it is put.
    pub kind: ProjectionKind,
}

impl ProjectImage {
    /// Changes the places of the corners on the image.
    ///
    /// # Errors
    /// Fails when no face is selected.
    pub fn apply(self, mesh: &mut EditMesh, selection: &MeshSelection) -> Result<(), OperationRefusal> {
        if selection.faces.is_empty() {
            return Err(OperationRefusal::NoFace);
        }
        let faces = &selection.faces;
        let placed = match self.kind {
            ProjectionKind::View(turn) => fit(flat(mesh, faces, |_| turn.inverse())),
            ProjectionKind::Box => fit(flat(mesh, faces, |face| {
                towards(main_axis(mesh.polygon(face).normal()))
            })),
            ProjectionKind::Fill => faces.iter().flat_map(|face| filled(mesh, *face)).collect(),
            ProjectionKind::Pieces(angle) => lay_out(pieces(mesh, faces, angle)),
        };
        for ((face, corner), place) in placed {
            let corner = mesh
                .faces
                .get_mut(face)
                .and_then(|face| face.corners.get_mut(corner));
            if let Some(corner) = corner {
                corner.coordinates = place;
            }
        }
        Ok(())
    }
}

/// The turn that makes a direction look at who reads the image.
fn towards(direction: Vec3) -> Quat {
    let up = if direction.y.abs() > 0.99 {
        Vec3::NEG_Z
    } else {
        Vec3::Y
    };
    let right = up.cross(direction).normalize_or(Vec3::X);
    let up = direction.cross(right);
    Quat::from_mat3(&Mat3::from_cols(right, up, direction)).inverse()
}

/// The axis a direction follows the most.
fn main_axis(direction: Vec3) -> Vec3 {
    let sizes = direction.abs();
    let mut axis = Vec3::ZERO;
    let largest = if sizes.x >= sizes.y && sizes.x >= sizes.z {
        0
    } else if sizes.y >= sizes.z {
        1
    } else {
        2
    };
    axis[largest] = if direction[largest] < 0.0 { -1.0 } else { 1.0 };
    axis
}

/// The corners of faces on a plane, each face being turned first. The image goes down.
fn flat(mesh: &EditMesh, faces: &BTreeSet<FaceKey>, turn: impl Fn(FaceKey) -> Quat) -> Piece {
    let corners = faces.iter().flat_map(|face| {
        let turn = turn(*face);
        let places = mesh.polygon(*face).places.into_iter().enumerate();
        places.map(move |(corner, place)| {
            let place = turn * place;
            ((*face, corner), Vec2::new(place.x, -place.y))
        })
    });
    corners.collect()
}

fn filled(mesh: &EditMesh, face: FaceKey) -> Piece {
    let turn = towards(mesh.polygon(face).normal());
    let piece = flat(mesh, &[face].into(), |_| turn);
    let (least, size) = box_of(&piece);
    let size = size.max(Vec2::splat(f32::MIN_POSITIVE));
    piece
        .into_iter()
        .map(|(corner, place)| (corner, (place - least) / size))
        .collect()
}

/// The least place of a piece, and its size.
fn box_of(piece: &Piece) -> (Vec2, Vec2) {
    let places = piece.iter().map(|(_, place)| *place);
    let least = places.clone().fold(Vec2::INFINITY, Vec2::min);
    let most = places.fold(Vec2::NEG_INFINITY, Vec2::max);
    (least, most - least)
}

/// A piece as large as the image, keeping its shape.
fn fit(piece: Piece) -> Piece {
    let (least, size) = box_of(&piece);
    let size = size.max_element().max(f32::MIN_POSITIVE);
    piece
        .into_iter()
        .map(|(corner, place)| (corner, (place - least) / size))
        .collect()
}

/// Flat pieces of faces that touch and look nearly the same way.
fn pieces(mesh: &EditMesh, faces: &BTreeSet<FaceKey>, angle: f32) -> Vec<Piece> {
    let looks: BTreeMap<_, _> = faces
        .iter()
        .map(|face| (*face, mesh.polygon(*face).normal()))
        .collect();
    let around = mesh.edges();
    let least = angle.to_radians().cos();
    let is_flat = |edge: EdgeKey| {
        let faces = around.get(&edge).into_iter().flatten();
        let looks: Vec<_> = faces.filter_map(|face| looks.get(face)).collect();
        matches!(looks[..], [first, second] if first.dot(*second) >= least)
    };
    face_groups(mesh, faces, is_flat)
        .iter()
        .map(|group| {
            let look: Vec3 = group.iter().map(|face| mesh.polygon(*face).area_vector()).sum();
            let turn = towards(look.normalize_or(Vec3::Z));
            flat(mesh, group, |_| turn)
        })
        .collect()
}

/// Puts pieces side by side on the image, row by row, the highest ones first.
fn lay_out(mut pieces: Vec<Piece>) -> Piece {
    pieces.sort_by(|first, second| box_of(second).1.y.total_cmp(&box_of(first).1.y));
    let boxes: Vec<_> = pieces.iter().map(box_of).collect();
    let area: f32 = boxes.iter().map(|(_, size)| size.x * size.y).sum();
    let widest = boxes
        .iter()
        .map(|(_, size)| size.max_element())
        .fold(0.0, f32::max);
    let mut side = area.sqrt().max(widest).max(f32::MIN_POSITIVE);
    let mut places = rows(&boxes, side);
    for _ in 0..LAYOUTS {
        if places.is_some() {
            break;
        }
        side *= LAYOUT_GROWTH;
        places = rows(&boxes, side);
    }
    let places = places.unwrap_or_else(|| vec![Vec2::ZERO; boxes.len()]);
    let pieces = pieces.into_iter().zip(boxes).zip(places);
    let placed = pieces.flat_map(|((piece, (least, _)), start)| {
        let corners = piece.into_iter();
        corners.map(move |(corner, place)| (corner, (place - least + start) / side))
    });
    placed.collect()
}

/// Where each box goes on a square sheet, or nothing when they do not all fit.
fn rows(boxes: &[(Vec2, Vec2)], side: f32) -> Option<Vec<Vec2>> {
    let gap = side * GAP;
    let mut start = Vec2::ZERO;
    let mut row = 0.0_f32;
    let mut places = Vec::new();
    for (_, size) in boxes {
        if start.x > 0.0 && start.x + size.x > side {
            start = Vec2::new(0.0, start.y + row + gap);
            row = 0.0;
        }
        if start.x + size.x > side || start.y + size.y > side {
            return None;
        }
        places.push(start);
        start.x += size.x + gap;
        row = row.max(size.y);
    }
    Some(places)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::selection::SelectionMode;
    use crate::mesh::testing::{cube, grid};

    fn placed(mut mesh: EditMesh, kind: ProjectionKind) -> EditMesh {
        let selection = MeshSelection::all(&mesh, SelectionMode::Faces);
        ProjectImage { kind }.apply(&mut mesh, &selection).expect("faces");
        for corner in mesh.faces.values().flat_map(|face| &face.corners) {
            let place = corner.coordinates;
            assert!(
                place.min_element() >= -1e-5 && place.max_element() <= 1.0 + 1e-5,
                "{kind:?} {place}"
            );
        }
        mesh
    }

    /// The least and the greatest places of a face on the image.
    fn image(mesh: &EditMesh, face: FaceKey) -> [Vec2; 2] {
        let places = mesh.faces[face].corners.iter().map(|corner| corner.coordinates);
        [
            places.clone().fold(Vec2::INFINITY, Vec2::min),
            places.fold(Vec2::NEG_INFINITY, Vec2::max),
        ]
    }

    #[test]
    fn a_view_puts_the_image_as_it_is_seen() {
        let mesh = placed(grid(2, 1).0, ProjectionKind::View(Quat::IDENTITY));
        for corner in mesh.faces.values().flat_map(|face| &face.corners) {
            let place = mesh.place(corner.vertex);
            assert!(
                corner
                    .coordinates
                    .abs_diff_eq(Vec2::new(place.x, 1.0 - place.y) / 2.0, 1e-5)
            );
        }
    }

    #[test]
    fn each_face_can_have_the_whole_image() {
        let mesh = placed(cube(), ProjectionKind::Fill);
        for face in mesh.faces.keys() {
            let [least, most] = image(&mesh, face);
            assert!(least.abs_diff_eq(Vec2::ZERO, 1e-5) && most.abs_diff_eq(Vec2::ONE, 1e-5));
        }
        let mesh = placed(cube(), ProjectionKind::Box);
        assert!(
            mesh.faces
                .keys()
                .all(|face| image(&mesh, face)[1].abs_diff_eq(Vec2::ONE, 1e-5))
        );
    }

    #[test]
    fn pieces_do_not_cover_one_another() {
        let mesh = placed(cube(), ProjectionKind::Pieces(30.0));
        let boxes: Vec<_> = mesh.faces.keys().map(|face| image(&mesh, face)).collect();
        for (position, [least, most]) in boxes.iter().enumerate() {
            for [other_least, other_most] in &boxes[position + 1..] {
                let covers = least.cmplt(*other_most).all() && other_least.cmplt(*most).all();
                assert!(!covers, "{boxes:?}");
            }
        }
    }
}
