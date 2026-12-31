//! Files to decode, and what is stored beside them.

mod decode;
mod neighbours;
mod source_file;

pub use decode::Decode;
pub use neighbours::{NeighbourError, Neighbours};
pub use source_file::SourceFile;
