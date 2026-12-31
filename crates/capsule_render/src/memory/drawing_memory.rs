use wgpu::util::StagingBelt;
use wgpu::{
    Buffer, BufferAddress, BufferDescriptor, BufferSize, BufferUsages, COPY_BUFFER_ALIGNMENT, CommandEncoder,
    Device,
};

use super::{DrawingData, SentData};
use crate::device::GraphicsDevice;

/// Size of the smallest memory, in bytes, which is enough for most drawings.
const SMALLEST_SIZE: BufferAddress = 1 << 16;

/// Memory of the graphics card that every drawing uses again.
///
/// New memory for each picture would make some of them late.
#[derive(Debug)]
pub(crate) struct DrawingMemory {
    /// What carries the data to the graphics card.
    belt: StagingBelt,
    buffer: Buffer,
}

impl DrawingMemory {
    /// Takes the memory most drawings need.
    pub(crate) fn new(graphics: &GraphicsDevice) -> Self {
        Self {
            belt: StagingBelt::new(graphics.device.clone(), SMALLEST_SIZE),
            buffer: new_buffer(&graphics.device, SMALLEST_SIZE),
        }
    }

    /// Sends the data of what the encoder draws next, once what it has already drawn has been read.
    pub(crate) fn send(
        &mut self,
        graphics: &GraphicsDevice,
        encoder: &mut CommandEncoder,
        data: &DrawingData,
    ) -> SentData {
        let bytes = data.bytes();
        let length = bytes.len() as BufferAddress;
        let size = length.next_multiple_of(COPY_BUFFER_ALIGNMENT);
        if size > self.buffer.size() {
            self.buffer = new_buffer(&graphics.device, size.next_power_of_two());
        }
        if let Some(size) = BufferSize::new(size) {
            let mut sent = self.belt.write_buffer(encoder, &self.buffer, 0, size);
            sent.slice(..bytes.len()).copy_from_slice(bytes);
            drop(sent);
            self.belt.finish_and_recall_on_submit(encoder);
        }
        SentData {
            buffer: self.buffer.clone(),
        }
    }
}

fn new_buffer(device: &Device, size: BufferAddress) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some("drawing"),
        size,
        usage: BufferUsages::UNIFORM | BufferUsages::STORAGE | BufferUsages::VERTEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
