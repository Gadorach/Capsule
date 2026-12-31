use std::collections::HashMap;

use crate::hsd::ArchiveWriter;

/// The different rows of numbers of an attribute.
#[derive(Debug, Clone, Default)]
pub(super) struct AttributeRows {
    content: Vec<u8>,
    places: HashMap<Vec<u8>, u16>,
}

impl AttributeRows {
    /// The place of a row, which is added when no other one is the same.
    pub(super) fn place(&mut self, row: &[u8]) -> u16 {
        let next = u16::try_from(self.places.len()).unwrap_or(u16::MAX);
        let place = *self.places.entry(row.to_vec()).or_insert(next);
        if place == next {
            self.content.extend(row);
        }
        place
    }

    /// The place of a row of numbers.
    pub(super) fn numbers(&mut self, numbers: &[f32]) -> u16 {
        let row: Vec<u8> = numbers.iter().flat_map(|number| number.to_be_bytes()).collect();
        self.place(&row)
    }

    /// Writes the rows, and tells where they are.
    pub(super) fn write(&self, writer: &mut ArchiveWriter) -> usize {
        writer.blocks(&self.content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_that_are_the_same_have_one_place() {
        let mut rows = AttributeRows::default();
        let places = [[1.0, 2.0], [3.0, 4.0], [1.0, 2.0]].map(|row| rows.numbers(&row));
        assert_eq!(places, [0, 1, 0]);
        assert_eq!(rows.content.len(), 16);
    }
}
