use bytemuck::{Pod, Zeroable};

/// Largest number of rows that are worked on at once.
const ROWS: usize = 32;
/// Width and height of the squares of pixels the graphics card shares out.
const WORKGROUP: u32 = 8;

/// The pixels of a part of a picture that are worked on at once, as the graphics card reads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub(super) struct NetworkArea {
    /// Width and height of the part of the picture, with what is around it.
    size: [u32; 2],
    first: [u32; 2],
    end: [u32; 2],
    /// Pixels between two rows of the painted picture.
    stride: u32,
    padding: u32,
}

impl NetworkArea {
    /// The pixels of a part of a picture that are `margin` pixels away from its sides at least, some rows at once.
    pub(super) fn rows(size: [usize; 2], margin: usize) -> impl Iterator<Item = Self> {
        let [width, height] = size;
        let end = height - margin;
        (margin..end).step_by(ROWS).map(move |top| Self {
            size: size.map(|length| length as u32),
            first: [margin, top].map(|place| place as u32),
            end: [width - margin, (top + ROWS).min(end)].map(|place| place as u32),
            stride: 0,
            padding: 0,
        })
    }

    /// The pixels of a part of a picture without the `margin` pixels around it, which are painted, if they are, on a
    /// picture whose rows are `stride` pixels from each other.
    pub(super) fn inside(size: [usize; 2], margin: usize, stride: u32) -> Self {
        Self {
            size: size.map(|length| length as u32),
            first: [margin as u32; 2],
            end: size.map(|length| (length - margin) as u32),
            stride,
            padding: 0,
        }
    }

    /// Largest number of areas each layer has in a part of a picture whose sides are `longest` pixels at most.
    pub(super) const fn most(longest: usize) -> usize {
        longest.div_ceil(ROWS)
    }

    /// Number of squares of pixels to share out, on each axis.
    pub(super) fn workgroups(&self) -> [u32; 2] {
        [0, 1].map(|axis| (self.end[axis] - self.first[axis]).div_ceil(WORKGROUP))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_go_from_a_margin_to_the_other() {
        let areas: Vec<_> = NetworkArea::rows([50, 70], 1).collect();
        let places: Vec<_> = areas.iter().map(|area| (area.first, area.end)).collect();
        assert_eq!(
            places,
            [([1, 1], [49, 33]), ([1, 33], [49, 65]), ([1, 65], [49, 69])]
        );
        assert_eq!(areas[0].workgroups(), [6, 4]);
        assert_eq!(areas[2].workgroups(), [6, 1]);
        assert!(areas.len() <= NetworkArea::most(70));
    }
}
