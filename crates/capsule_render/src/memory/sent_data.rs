use std::num::NonZeroU64;

use wgpu::{BindingResource, Buffer, BufferBinding, BufferSlice};

use super::DataPart;

/// The data of a drawing in the graphics card.
#[derive(Debug, Clone)]
pub(crate) struct SentData {
    pub(super) buffer: Buffer,
}

impl SentData {
    /// Some values, for a binding.
    pub(crate) fn binding(&self, part: DataPart) -> BindingResource<'_> {
        BindingResource::Buffer(BufferBinding {
            buffer: &self.buffer,
            offset: part.start,
            size: NonZeroU64::new(part.size),
        })
    }

    /// Some values, for the vertices or the instances of a drawing.
    pub(crate) fn slice(&self, part: DataPart) -> BufferSlice<'_> {
        self.buffer.slice(part.start..part.start + part.size)
    }
}
