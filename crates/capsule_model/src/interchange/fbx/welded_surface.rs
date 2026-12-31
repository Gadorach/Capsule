use std::collections::{BTreeMap, BTreeSet, HashMap};

use glam::Vec3;

use crate::interchange::written::seen_triangles;
use crate::mesh::{JOINTS_PER_VERTEX, Mesh, Vertex};

/// What tells whether two corners are at the same point of a surface.
type PointKey = ([u32; 3], [(u16, u32); JOINTS_PER_VERTEX]);

/// A surface whose corners that are at the same place and move together share a point.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct WeldedSurface {
    /// The points.
    pub(super) points: Vec<Vec3>,
    /// The point of each corner of the surface, which means nothing for those of no triangle that is seen.
    pub(super) corners: Vec<u32>,
    /// The points each joint moves, with how much of them it carries.
    pub(super) shares: BTreeMap<u16, Vec<(u32, f32)>>,
}

impl WeldedSurface {
    /// Finds the points of the triangles of a surface that are seen.
    pub(super) fn new(mesh: &Mesh) -> Self {
        let mut welded = Self::default();
        let used: BTreeSet<u32> = seen_triangles(mesh).flatten().collect();
        let mut known: HashMap<PointKey, u32> = HashMap::new();
        for (position, corner) in (0..).zip(&mesh.vertices) {
            if !used.contains(&position) {
                welded.corners.push(0);
                continue;
            }
            let next = u32::try_from(known.len()).unwrap_or(u32::MAX);
            let point = *known.entry(key(corner)).or_insert(next);
            welded.corners.push(point);
            if point != next {
                continue;
            }
            welded.points.push(corner.position);
            for (joint, share) in shares(corner) {
                welded.shares.entry(joint).or_default().push((point, share));
            }
        }
        welded
    }
}

fn key(corner: &Vertex) -> PointKey {
    // Zero has two signs that are the same place.
    let place = corner.position.to_array().map(|value| (value + 0.0).to_bits());
    let mut key = [(0, 0); JOINTS_PER_VERTEX];
    for (own, (joint, share)) in key.iter_mut().zip(shares(corner)) {
        *own = (joint, share.to_bits());
    }
    (place, key)
}

/// The joints that carry a corner, each one being there once.
fn shares(corner: &Vertex) -> BTreeMap<u16, f32> {
    let mut shares = BTreeMap::new();
    let all = corner.joints.iter().zip(&corner.weights);
    for (joint, share) in all.filter(|(_, share)| **share > 0.0) {
        *shares.entry(*joint).or_default() += share;
    }
    shares
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec4};

    use super::*;
    use crate::mesh::{FaceCulling, MeshShapes};

    #[test]
    fn corners_at_the_same_place_that_move_together_are_one_point() {
        let corner = |x: f32, joints, weights| Vertex {
            position: Vec3::X * x,
            normal: Vec3::Y,
            coordinates: Vec2::splat(x),
            colour: Vec4::ONE,
            joints,
            weights,
        };
        let mesh = Mesh {
            part: 0,
            joint: 2,
            material: 0,
            culling: FaceCulling::Back,
            vertices: vec![
                corner(0.0, [2, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]),
                corner(-0.0, [2, 2, 0, 0], [0.5, 0.5, 0.0, 0.0]),
                corner(0.0, [3, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]),
                corner(1.0, [2, 3, 0, 0], [0.75, 0.25, 0.0, 0.0]),
            ],
            indices: vec![0, 1, 2, 1, 2, 3],
            shapes: MeshShapes::default(),
        };
        let welded = WeldedSurface::new(&mesh);
        assert_eq!(welded.corners, [0, 0, 1, 2]);
        assert_eq!(welded.points, [Vec3::ZERO, Vec3::ZERO, Vec3::X]);
        assert_eq!(welded.shares[&2], [(0, 1.0), (2, 0.75)]);
        assert_eq!(welded.shares[&3], [(1, 1.0), (2, 0.25)]);
    }
}
