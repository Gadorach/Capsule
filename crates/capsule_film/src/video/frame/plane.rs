use std::ops::Range;

/// A square of a plane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::video) struct Square {
    /// Its upper left corner.
    pub(in crate::video) corner: [usize; 2],
    /// Its width, which is also its height.
    pub(in crate::video) length: usize,
}

/// One value for each pixel, or for each square of four pixels.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plane {
    /// Number of values in a row, which can be more than those that are shown.
    pub width: usize,
    /// Number of rows, which can be more than those that are shown.
    pub height: usize,
    /// The values, row after row.
    pub values: Vec<u8>,
}

impl Plane {
    pub(super) fn new([width, height]: [usize; 2]) -> Self {
        Self {
            width,
            height,
            values: vec![0; width * height],
        }
    }

    /// Whether a square is in the plane.
    pub(in crate::video) const fn contains(&self, square: Square) -> bool {
        let Square {
            corner: [left, top],
            length,
        } = square;
        left + length <= self.width && top + length <= self.height
    }

    /// `length` values of a row.
    pub(in crate::video) fn line(&self, [left, top]: [usize; 2], length: usize) -> &[u8] {
        &self.values[self.range([left, top], length)]
    }

    /// `length` values of a row, to change them.
    pub(in crate::video) fn line_mut(&mut self, [left, top]: [usize; 2], length: usize) -> &mut [u8] {
        let range = self.range([left, top], length);
        &mut self.values[range]
    }

    const fn range(&self, [left, top]: [usize; 2], length: usize) -> Range<usize> {
        let start = top * self.width + left;
        start..start + length
    }
}
