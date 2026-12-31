use std::collections::HashMap;

use glam::{IVec3, Vec3};

/// Finds what is at a place, but for some rounding.
#[derive(Debug, Clone)]
pub(super) struct PlaceGrid {
    reach: f32,
    /// What is in each cube of space, whose sides are as long as the reach.
    cells: HashMap<IVec3, Vec<(u32, Vec3)>>,
}

impl PlaceGrid {
    /// Numbers places in their order, those that are nearer than `reach` along every axis being the same one.
    pub(super) fn new(reach: f32, places: impl IntoIterator<Item = Vec3>) -> Self {
        let mut grid = Self {
            reach,
            cells: HashMap::new(),
        };
        for (position, place) in (0..).zip(places) {
            grid.cells
                .entry(grid.cell(place))
                .or_default()
                .push((position, place));
        }
        grid
    }

    /// The numbers of all that is at a place.
    pub(super) fn at(&self, place: Vec3) -> impl Iterator<Item = u32> {
        let cell = self.cell(place);
        let around =
            (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| IVec3::new(x, y, z))));
        let near = around
            .filter_map(move |step| self.cells.get(&(cell + step)))
            .flatten();
        near.filter(move |(_, own)| own.abs_diff_eq(place, self.reach))
            .map(|(position, _)| *position)
    }

    /// Whether two places are the same one.
    pub(super) fn is_same(&self, first: Vec3, second: Vec3) -> bool {
        first.abs_diff_eq(second, self.reach)
    }

    fn cell(&self, place: Vec3) -> IVec3 {
        (place / self.reach).floor().as_ivec3()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_found_across_the_sides_of_the_cubes() {
        let grid = PlaceGrid::new(0.5, [Vec3::splat(0.99), Vec3::splat(1.01), Vec3::splat(3.0)]);
        let mut found: Vec<_> = grid.at(Vec3::ONE).collect();
        found.sort_unstable();
        assert_eq!(found, [0, 1]);
        assert_eq!(grid.at(Vec3::splat(2.0)).count(), 0);
    }
}
