use super::ENLARGEMENT;

/// Largest width and height of the part of a picture that is made larger at once.
const LONGEST_SIDE: usize = 128;

/// A part of a picture that is made larger at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PictureTile {
    /// Its first column and its first row.
    pub(super) corner: [usize; 2],
    /// Its width and its height.
    pub(super) size: [usize; 2],
}

impl PictureTile {
    /// Largest width and height of a tile with what is around it, `reach` pixels on each side.
    pub(super) const fn longest_side(reach: usize) -> usize {
        LONGEST_SIDE + 2 * reach
    }

    /// The parts of a picture, row after row.
    pub(super) fn all(size: [usize; 2]) -> impl Iterator<Item = Self> {
        let [width, height] = size;
        let rows = (0..height).step_by(LONGEST_SIDE);
        rows.flat_map(move |top| {
            (0..width).step_by(LONGEST_SIDE).map(move |left| Self {
                corner: [left, top],
                size: [LONGEST_SIDE.min(width - left), LONGEST_SIDE.min(height - top)],
            })
        })
    }

    /// Its width and its height with what is around it.
    pub(super) fn surrounded(&self, reach: usize) -> [usize; 2] {
        self.size.map(|length| length + 2 * reach)
    }

    /// Where it is on the larger picture.
    pub(super) fn larger_corner(&self) -> [u32; 2] {
        self.corner.map(|place| place as u32 * ENLARGEMENT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tiles_cover_a_picture_once() {
        let tiles: Vec<_> = PictureTile::all([200, 64]).collect();
        let first = PictureTile {
            corner: [0, 0],
            size: [128, 64],
        };
        let second = PictureTile {
            corner: [128, 0],
            size: [72, 64],
        };
        assert_eq!(tiles, [first, second]);
        assert_eq!(second.surrounded(18), [108, 100]);
        assert_eq!(second.larger_corner(), [256, 0]);
        let area: usize = PictureTile::all([300, 500])
            .map(|tile| tile.size[0] * tile.size[1])
            .sum();
        assert_eq!(area, 300 * 500);
    }
}
