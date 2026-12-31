//! What the graphics card reads of each drawing.

mod drawing_data;
mod drawing_memory;
mod sent_data;

pub(crate) use drawing_data::{DataPart, DrawingData};
pub(crate) use drawing_memory::DrawingMemory;
pub(crate) use sent_data::SentData;
