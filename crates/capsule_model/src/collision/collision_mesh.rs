use glam::{Vec2, Vec3Swizzles};

use super::CollisionTriangle;

/// Cells along the longest side of a mesh.
const CELLS_PER_SIDE: f32 = 32.0;
const SMALLEST_CELL: f32 = 1.0;

/// Collision pieces sorted in square cells.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CollisionMesh {
    /// Corner of the first cell, on X and Z.
    pub origin: Vec2,
    /// Length of a cell's side.
    pub cell_size: f32,
    /// Number of cells along X.
    pub rows: usize,
    /// Number of cells along Z.
    pub columns: usize,
    /// Pieces of the mesh.
    pub triangles: Vec<CollisionTriangle>,
    /// Pieces touching each cell, cells along Z first.
    pub cells: Vec<Vec<usize>>,
}

impl CollisionMesh {
    /// Sorts pieces in cells.
    #[must_use]
    pub fn new(triangles: Vec<CollisionTriangle>) -> Self {
        let corners = || triangles.iter().flat_map(|triangle| triangle.corners);
        let Some(first) = corners().next() else {
            return Self::default();
        };
        let (minimum, maximum) = corners().fold((first, first), |(minimum, maximum), corner| {
            (minimum.min(corner), maximum.max(corner))
        });
        let origin = minimum.xz();
        let size = maximum.xz() - origin;
        let cell_size = (size.max_element() / CELLS_PER_SIDE).max(SMALLEST_CELL);
        // The far edge belongs to the last cell.
        let last = (size / cell_size).as_usizevec2();
        let (rows, columns) = (last.x + 1, last.y + 1);
        let mut cells = vec![Vec::new(); rows * columns];
        for (index, triangle) in triangles.iter().enumerate() {
            let [first, second, third] = triangle.corners.map(|corner| corner.xz() - origin);
            let from = (first.min(second).min(third) / cell_size).as_usizevec2();
            let to = (first.max(second).max(third) / cell_size).as_usizevec2();
            for row in from.x..=to.x.min(last.x) {
                for column in from.y..=to.y.min(last.y) {
                    cells[row * columns + column].push(index);
                }
            }
        }
        Self {
            origin,
            cell_size,
            rows,
            columns,
            triangles,
            cells,
        }
    }

    /// Pieces in the cell that contains the point (`x`, `z`).
    pub fn triangles_near(&self, x: f32, z: f32) -> impl Iterator<Item = &CollisionTriangle> {
        self.cell_at(x, z)
            .into_iter()
            .flatten()
            .filter_map(|&index| self.triangles.get(index))
    }

    /// Pieces in the cells at most `distance` away from the point (`x`, `z`) on each axis.
    ///
    /// A piece that touches several cells comes several times.
    pub fn triangles_around(
        &self,
        x: f32,
        z: f32,
        distance: f32,
    ) -> impl Iterator<Item = &CollisionTriangle> {
        let point = Vec2::new(x, z) - self.origin;
        let first = ((point - distance) / self.cell_size)
            .max(Vec2::ZERO)
            .as_usizevec2();
        let last = ((point + distance) / self.cell_size)
            .max(Vec2::ZERO)
            .as_usizevec2();
        let rows = first.x..last.x.saturating_add(1).min(self.rows);
        rows.flat_map(move |row| {
            let columns = first.y..last.y.saturating_add(1).min(self.columns);
            columns.filter_map(move |column| self.cells.get(row * self.columns + column))
        })
        .flatten()
        .filter_map(|&index| self.triangles.get(index))
    }

    fn cell_at(&self, x: f32, z: f32) -> Option<&Vec<usize>> {
        let cell = (Vec2::new(x, z) - self.origin) / self.cell_size;
        if !(cell.x >= 0.0 && cell.y >= 0.0) {
            return None;
        }
        let (row, column) = (cell.x as usize, cell.y as usize);
        if row < self.rows && column < self.columns {
            self.cells.get(row * self.columns + column)
        } else {
            None
        }
    }

    /// Heights of every piece above or below the point (`x`, `z`).
    pub fn heights_at(&self, x: f32, z: f32) -> impl Iterator<Item = f32> {
        self.triangles_near(x, z)
            .filter_map(move |triangle| triangle.height_at(x, z))
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    /// Two cells along X, with a piece in each and one in both.
    fn mesh() -> CollisionMesh {
        let piece = |start: f32| CollisionTriangle {
            corners: [Vec3::X, Vec3::Z, Vec3::ZERO].map(|corner| corner + Vec3::X * start),
            normal: Vec3::Y,
        };
        CollisionMesh {
            origin: Vec2::ZERO,
            cell_size: 10.0,
            rows: 2,
            columns: 1,
            triangles: vec![piece(0.0), piece(9.5), piece(15.0)],
            cells: vec![vec![0, 1], vec![1, 2]],
        }
    }

    #[test]
    fn pieces_are_found_by_cell() {
        assert_eq!(mesh().triangles_near(5.0, 5.0).count(), 2);
        assert_eq!(mesh().triangles_near(-1.0, 5.0).count(), 0);
        assert_eq!(mesh().triangles_around(8.0, 5.0, 1.0).count(), 2);
        assert_eq!(mesh().triangles_around(9.5, 5.0, 1.0).count(), 4);
        assert_eq!(mesh().triangles_around(500.0, 500.0, 1.0).count(), 0);
    }

    #[test]
    fn every_piece_is_in_the_cells_it_touches() {
        let floor = |x: f32, height: f32| CollisionTriangle {
            corners: [(0.0, 0.0), (0.0, 100.0), (100.0, 0.0)].map(|(dx, z)| Vec3::new(x + dx, height, z)),
            normal: Vec3::Y,
        };
        let mesh = CollisionMesh::new(vec![floor(-500.0, 1.0), floor(400.0, 2.0)]);
        assert_eq!(mesh.heights_at(-490.0, 10.0).collect::<Vec<_>>(), [1.0]);
        assert_eq!(mesh.heights_at(410.0, 10.0).collect::<Vec<_>>(), [2.0]);
        assert_eq!(mesh.heights_at(500.0, 0.0).collect::<Vec<_>>(), [2.0]);
        assert_eq!(mesh.heights_at(0.0, 10.0).count(), 0);
        assert_eq!(CollisionMesh::new(Vec::new()), CollisionMesh::default());
    }

    #[test]
    fn an_empty_mesh_has_no_piece() {
        assert_eq!(
            CollisionMesh::default().triangles_around(5.0, 5.0, 1.0).count(),
            0
        );
        assert_eq!(CollisionMesh::default().heights_at(5.0, 5.0).count(), 0);
    }
}
