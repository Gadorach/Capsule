use std::collections::BTreeMap;

use capsule_model::polygon::{Polygon, face_triangles};

use crate::mesh::EditMesh;
use crate::mesh::element::{EdgeKey, EditFace, EditVertex, FaceCorner, FaceKey, VertexKey, VertexWeights};

/// Sides of a triangle and of a square, which have patterns of their own.
const TRIANGLE: usize = 3;
const SQUARE: usize = 4;

/// The places where each edge is cut, as shares of its length from its first vertex to its second one.
pub(super) type EdgeCuts = BTreeMap<EdgeKey, Vec<f32>>;

/// Cuts edges, and the faces they are the sides of.
///
/// `cuts` has the same number of places for every edge. The vertices that are added are returned.
pub(super) fn cut_faces(mesh: &mut EditMesh, cuts: &EdgeCuts) -> Vec<VertexKey> {
    let mut points: BTreeMap<EdgeKey, Vec<VertexKey>> = BTreeMap::new();
    for (edge, shares) in cuts {
        let [first, second] = edge.ends();
        let added = shares
            .iter()
            .map(|share| add_between(mesh, &[(first, 1.0 - share), (second, *share)]));
        points.insert(*edge, added.collect());
    }
    let mut added: Vec<_> = points.values().flatten().copied().collect();
    let is_cut = |face: &EditFace| face.edges().any(|edge| cuts.contains_key(&edge));
    let faces: Vec<_> = mesh
        .faces
        .iter()
        .filter(|(_, face)| is_cut(face))
        .map(|(key, _)| key)
        .collect();
    for key in faces {
        let Some(face) = mesh.faces.remove(key) else {
            continue;
        };
        let sides = face
            .edges()
            .enumerate()
            .map(|(side, edge)| side_corners(&face, side, edge, cuts, &points));
        let sides: Vec<_> = sides.collect();
        added.extend(cut_face(mesh, &face, &sides));
    }
    let loose: Vec<_> = mesh
        .loose_edges
        .iter()
        .filter(|edge| cuts.contains_key(edge))
        .copied()
        .collect();
    for edge in loose {
        mesh.loose_edges.remove(&edge);
        let [first, second] = edge.ends();
        let line: Vec<_> = [first]
            .into_iter()
            .chain(points[&edge].iter().copied())
            .chain([second])
            .collect();
        let steps = line.windows(2).map(|step| EdgeKey::new(step[0], step[1]));
        mesh.loose_edges.extend(steps);
    }
    added
}

/// Adds a vertex between others, given their shares.
fn add_between(mesh: &mut EditMesh, sources: &[(VertexKey, f32)]) -> VertexKey {
    let place = sources
        .iter()
        .map(|(vertex, share)| mesh.place(*vertex) * *share)
        .sum();
    let weights = sources
        .iter()
        .filter_map(|(vertex, share)| Some((mesh.vertices.get(*vertex)?.weights, *share)));
    let weights = VertexWeights::blend(weights);
    mesh.vertices.insert(EditVertex {
        position: place,
        weights,
    })
}

/// The corners a side has gained, in the order of the face.
fn side_corners(
    face: &EditFace,
    side: usize,
    edge: EdgeKey,
    cuts: &EdgeCuts,
    points: &BTreeMap<EdgeKey, Vec<VertexKey>>,
) -> Vec<FaceCorner> {
    let (Some(shares), Some(points)) = (cuts.get(&edge), points.get(&edge)) else {
        return Vec::new();
    };
    let [start, end] = [side, (side + 1) % face.corners.len()].map(|corner| &face.corners[corner]);
    let goes_back = edge.ends()[0] != start.vertex;
    let mut corners: Vec<_> = shares
        .iter()
        .zip(points)
        .map(|(share, point)| {
            let share = if goes_back { 1.0 - share } else { *share };
            FaceCorner::blend(*point, [(start, 1.0 - share), (end, share)].into_iter())
        })
        .collect();
    if goes_back {
        corners.reverse();
    }
    corners
}

/// Puts smaller faces in the place of one, and returns the vertices added inside it.
fn cut_face(mesh: &mut EditMesh, face: &EditFace, sides: &[Vec<FaceCorner>]) -> Vec<VertexKey> {
    let cut: Vec<_> = (0..sides.len()).filter(|side| !sides[*side].is_empty()).collect();
    let count = cut.first().map_or(0, |side| sides[*side].len());
    match (face.corners.len(), &cut[..]) {
        (SQUARE, [_, _, _, _]) => square_grid(mesh, face, sides, count),
        (TRIANGLE, [_, _, _]) => triangle_grid(mesh, face, sides, count),
        (SQUARE, [first, second]) if second - first == 2 => {
            ladder(mesh, face, sides, *first);
            Vec::new()
        }
        (TRIANGLE, [side]) => {
            fan(mesh, face, &sides[*side], *side);
            Vec::new()
        }
        _ => {
            add_triangles(mesh, face, sides);
            Vec::new()
        }
    }
}

fn add(
    mesh: &mut EditMesh,
    face: &EditFace,
    corners: impl IntoIterator<Item = FaceCorner>,
) -> Option<FaceKey> {
    mesh.add_face(EditFace {
        surface: face.surface,
        corners: corners.into_iter().collect(),
    })
}

/// Faces from a side to the one across it, which are both cut.
fn ladder(mesh: &mut EditMesh, face: &EditFace, sides: &[Vec<FaceCorner>], first: usize) {
    let line = |side: usize| line(face, sides, side);
    let mut across = line(first + 2);
    across.reverse();
    let steps = line(first).into_iter().zip(across);
    let steps: Vec<_> = steps.collect();
    for step in steps.windows(2) {
        let [(start, far_start), (end, far_end)] = step else {
            continue;
        };
        add(
            mesh,
            face,
            [far_start, start, end, far_end].map(FaceCorner::clone),
        );
    }
}

/// Triangles from the only side that is cut to the corner across it.
fn fan(mesh: &mut EditMesh, face: &EditFace, points: &[FaceCorner], side: usize) {
    let corner = |step: usize| face.corners[(side + step) % TRIANGLE].clone();
    let line: Vec<_> = [corner(0)]
        .into_iter()
        .chain(points.iter().cloned())
        .chain([corner(1)])
        .collect();
    for step in line.windows(2) {
        add(mesh, face, [corner(2), step[0].clone(), step[1].clone()]);
    }
}

/// A side with the corners it has gained, its two ends included.
fn line(face: &EditFace, sides: &[Vec<FaceCorner>], side: usize) -> Vec<FaceCorner> {
    let count = face.corners.len();
    let ends = [side, side + 1].map(|corner| face.corners[corner % count].clone());
    let [start, end] = ends;
    [start]
        .into_iter()
        .chain(sides[side % count].iter().cloned())
        .chain([end])
        .collect()
}

/// Squares in a face with four sides that are all cut.
fn square_grid(
    mesh: &mut EditMesh,
    face: &EditFace,
    sides: &[Vec<FaceCorner>],
    count: usize,
) -> Vec<VertexKey> {
    // The first side goes along a row, and the two next to it from row to row.
    let first = line(face, sides, 0);
    let mut last = line(face, sides, 2);
    last.reverse();
    let mut starts = line(face, sides, 3);
    starts.reverse();
    let ends = line(face, sides, 1);
    let mut inside = Vec::new();
    let mut rows = vec![first];
    for row in 1..=count {
        let (start, end) = (starts[row].clone(), ends[row].clone());
        let corners = (1..=count).map(|column| {
            let share = column as f32 / (count + 1) as f32;
            let vertex = add_between(mesh, &[(start.vertex, 1.0 - share), (end.vertex, share)]);
            inside.push(vertex);
            FaceCorner::blend(vertex, [(&start, 1.0 - share), (&end, share)].into_iter())
        });
        let corners: Vec<_> = corners.collect();
        rows.push([start.clone()].into_iter().chain(corners).chain([end]).collect());
    }
    rows.push(last);
    for pair in rows.windows(2) {
        let [near, far] = pair else {
            continue;
        };
        for column in 0..=count {
            let corners = [&far[column], &near[column], &near[column + 1], &far[column + 1]];
            add(mesh, face, corners.map(FaceCorner::clone));
        }
    }
    inside
}

/// Triangles in a triangle whose sides are all cut.
fn triangle_grid(
    mesh: &mut EditMesh,
    face: &EditFace,
    sides: &[Vec<FaceCorner>],
    count: usize,
) -> Vec<VertexKey> {
    // Rows go from the first corner to the side across it, each one having a corner more than the last.
    let steps = count + 1;
    let starts = line(face, sides, 0);
    let mut ends = line(face, sides, 2);
    ends.reverse();
    let across = line(face, sides, 1);
    let mut inside = Vec::new();
    let mut rows = vec![vec![starts[0].clone()]];
    for row in 1..steps {
        let (start, end) = (starts[row].clone(), ends[row].clone());
        let middle = (1..row).map(|column| {
            let share = column as f32 / row as f32;
            let vertex = add_between(mesh, &[(start.vertex, 1.0 - share), (end.vertex, share)]);
            inside.push(vertex);
            FaceCorner::blend(vertex, [(&start, 1.0 - share), (&end, share)].into_iter())
        });
        let middle: Vec<_> = middle.collect();
        rows.push([start.clone()].into_iter().chain(middle).chain([end]).collect());
    }
    rows.push(across);
    for pair in rows.windows(2) {
        let [near, far] = pair else {
            continue;
        };
        for column in 0..near.len() {
            let corners = [&near[column], &far[column], &far[column + 1]];
            add(mesh, face, corners.map(FaceCorner::clone));
            if let Some(next) = near.get(column + 1) {
                add(
                    mesh,
                    face,
                    [&near[column], &far[column + 1], next].map(FaceCorner::clone),
                );
            }
        }
    }
    inside
}

/// Triangles between the corners of a face and those its sides have gained.
fn add_triangles(mesh: &mut EditMesh, face: &EditFace, sides: &[Vec<FaceCorner>]) {
    let around = (0..sides.len()).flat_map(|side| {
        let mut line = line(face, sides, side);
        line.pop();
        line
    });
    let around: Vec<_> = around.collect();
    let polygon = Polygon {
        places: around.iter().map(|corner| mesh.place(corner.vertex)).collect(),
    };
    for triangle in face_triangles(&polygon) {
        add(mesh, face, triangle.map(|corner| around[corner].clone()));
    }
}
