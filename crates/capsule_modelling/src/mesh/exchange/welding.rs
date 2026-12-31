use std::collections::HashMap;

use glam::IVec3;
use slotmap::SlotMap;

use super::weld_reach::WeldReach;
use crate::mesh::element::{EditVertex, VertexKey};

/// Finds the vertices that are at the same place and that the same joints carry.
#[derive(Debug)]
pub(super) struct Welding {
    reach: WeldReach,
    /// The vertices in each cube of space, whose sides are twice as long as the reach.
    cells: HashMap<IVec3, Vec<VertexKey>>,
}

impl Welding {
    /// A welding for a part.
    pub(super) fn new(reach: WeldReach) -> Self {
        Self {
            reach,
            cells: HashMap::new(),
        }
    }

    /// The vertex that is at a place, which is added if there is none yet.
    pub(super) fn vertex(
        &mut self,
        vertices: &mut SlotMap<VertexKey, EditVertex>,
        vertex: EditVertex,
    ) -> VertexKey {
        let scaled = vertex.position / (self.reach.0 * 2.0);
        let cell = scaled.floor().as_ivec3();
        let nearest = (scaled - scaled.floor() - 0.5).signum().as_ivec3();
        let around = (0..CORNERS).map(|corner| {
            let step = IVec3::from_array(std::array::from_fn(|axis| (corner >> axis) & 1));
            cell + step * nearest
        });
        let same = |other: &VertexKey| {
            let other = vertices.get(*other);
            other.is_some_and(|other| self.reach.welds(other, &vertex))
        };
        let found = around.into_iter().find_map(|cell| {
            let vertices = self.cells.get(&cell)?;
            vertices.iter().copied().find(same)
        });
        found.unwrap_or_else(|| {
            let key = vertices.insert(vertex);
            self.cells.entry(cell).or_default().push(key);
            key
        })
    }
}

/// Corners of a cube.
const CORNERS: i32 = 8;

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::mesh::element::VertexWeights;

    #[test]
    fn only_vertices_that_are_the_same_are_welded() {
        let mut vertices = SlotMap::with_key();
        let far = Vec3::new(100.0, -3.0, 7.0);
        let mut welding = Welding::new(WeldReach::of([far].into_iter()));
        let vertex = |position, joint| EditVertex {
            position,
            weights: VertexWeights::whole(joint),
        };
        let first = welding.vertex(&mut vertices, vertex(far, 1));
        let close = far + Vec3::new(1.5e-5, -1.5e-6, 1.0e-6);
        assert_eq!(welding.vertex(&mut vertices, vertex(close, 1)), first);
        assert_ne!(welding.vertex(&mut vertices, vertex(far, 2)), first);
        assert_ne!(
            welding.vertex(&mut vertices, vertex(far + Vec3::X * 0.01, 1)),
            first
        );
        assert_eq!(vertices.len(), 3);
    }

    #[test]
    fn a_vertex_is_found_from_the_next_cube_of_space() {
        let mut vertices = SlotMap::with_key();
        let mut welding = Welding::new(WeldReach::of([Vec3::ONE].into_iter()));
        let step = welding.reach.0 * 0.6;
        let vertex = |position| EditVertex {
            position,
            ..EditVertex::default()
        };
        let first = welding.vertex(&mut vertices, vertex(Vec3::splat(-step / 2.0)));
        assert_eq!(
            welding.vertex(&mut vertices, vertex(Vec3::splat(step / 2.0))),
            first
        );
    }
}
