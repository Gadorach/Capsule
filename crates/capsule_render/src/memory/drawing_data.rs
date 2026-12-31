use bytemuck::Pod;
use wgpu::BufferAddress;

/// Bytes between the places where a part can start, which suit the bindings of every graphics card.
const PART_ALIGNMENT: usize = 256;

/// Everything a drawing needs, gathered to be sent at once.
#[derive(Debug, Clone, Default)]
pub(crate) struct DrawingData {
    bytes: Vec<u8>,
}

/// Where some values are in the data of a drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DataPart {
    pub(super) start: BufferAddress,
    pub(super) size: BufferAddress,
}

impl DrawingData {
    /// Adds values, and tells where they are.
    pub(crate) fn add<T: Pod>(&mut self, values: &[T]) -> DataPart {
        self.bytes
            .resize(self.bytes.len().next_multiple_of(PART_ALIGNMENT), 0);
        let start = self.bytes.len() as BufferAddress;
        let values: &[u8] = bytemuck::cast_slice(values);
        self.bytes.extend_from_slice(values);
        DataPart {
            start,
            size: values.len() as BufferAddress,
        }
    }

    /// The bytes of every part.
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_starts_where_a_binding_can() {
        let mut data = DrawingData::default();
        let first = data.add(&[1_u32, 2, 3]);
        let second = data.add(&[4_u32]);
        assert_eq!((first.start, first.size), (0, 12));
        assert_eq!((second.start, second.size), (256, 4));
        assert_eq!(data.bytes().len(), 260);
        assert_eq!(data.bytes()[..4], 1_u32.to_ne_bytes());
        assert_eq!(data.bytes()[256..], 4_u32.to_ne_bytes());
    }
}
