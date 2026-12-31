use glam::Vec2;

/// Cells along the longest side of an area.
const CELLS: f32 = 128.0;

/// What some triangles cover of a picture, as cells.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct CoveredArea {
    /// The corner of the first cell.
    corner: Vec2,
    /// Side of a cell.
    pub cell: f32,
    /// Cells in a row, then in a column.
    size: [usize; 2],
    is_covered: Vec<bool>,
}

impl CoveredArea {
    /// What some triangles cover, unless they have no size on the picture.
    pub fn of(triangles: &[[Vec2; 3]]) -> Option<Self> {
        let places = || triangles.iter().flatten();
        let least = places().copied().reduce(Vec2::min)?;
        let greatest = places().copied().reduce(Vec2::max)?;
        let cell = (greatest - least).max_element() / CELLS;
        if !cell.is_normal() {
            return None;
        }
        let size = ((greatest - least) / cell).to_array();
        let size = size.map(|length| length as usize + 1);
        let mut area = Self {
            corner: least,
            cell,
            size,
            is_covered: vec![false; size[0] * size[1]],
        };
        for corners in triangles {
            area.cover(*corners);
        }
        Some(area)
    }

    /// Whether a place is covered.
    pub fn has(&self, place: Vec2) -> bool {
        self.position(place)
            .is_some_and(|position| self.is_covered[position])
    }

    fn position(&self, place: Vec2) -> Option<usize> {
        let [across, down] = ((place - self.corner) / self.cell).floor().to_array();
        let [width, height] = self.size;
        let is_inside = across >= 0.0 && down >= 0.0 && across < width as f32 && down < height as f32;
        is_inside.then(|| down as usize * width + across as usize)
    }

    /// Covers the cells whose middle is in a triangle, and those its sides go through.
    fn cover(&mut self, corners: [Vec2; 3]) {
        let [first, second, third] = corners;
        for [from, to] in [[first, second], [second, third], [third, first]] {
            let steps = (from.distance(to) / self.cell).ceil() as usize;
            for step in 0..=steps {
                let place = from.lerp(to, step as f32 / steps.max(1) as f32);
                if let Some(position) = self.position(place) {
                    self.is_covered[position] = true;
                }
            }
        }
        let cells = |place: Vec2| ((place - self.corner) / self.cell).as_usizevec2();
        let least = cells(first.min(second).min(third));
        let greatest = cells(first.max(second).max(third));
        for down in least.y..=greatest.y.min(self.size[1] - 1) {
            for across in least.x..=greatest.x.min(self.size[0] - 1) {
                let middle = self.corner + (Vec2::new(across as f32, down as f32) + 0.5) * self.cell;
                if is_in(corners, middle) {
                    self.is_covered[down * self.size[0] + across] = true;
                }
            }
        }
    }
}

/// Whether a place is in a triangle, whichever way it turns.
fn is_in([first, second, third]: [Vec2; 3], place: Vec2) -> bool {
    let sides = [[first, second], [second, third], [third, first]];
    let sides = sides.map(|[from, to]| (to - from).perp_dot(place - from));
    sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_triangle_covers_its_half_of_a_square() {
        let corners = [Vec2::ZERO, Vec2::X, Vec2::Y];
        for corners in [corners, [corners[0], corners[2], corners[1]]] {
            let area = CoveredArea::of(&[corners]).expect("an area");
            assert!(area.has(Vec2::splat(0.25)));
            assert!(!area.has(Vec2::splat(0.75)));
            assert!(!area.has(Vec2::splat(-0.1)));
        }
        assert_eq!(CoveredArea::of(&[[Vec2::ONE; 3]]), None);
    }
}
