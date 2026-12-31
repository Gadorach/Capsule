//! The file of a film, where the pictures and the sound are mixed.

mod packet;
mod program_stream;

pub use packet::{Packet, PacketKind};
pub use program_stream::ProgramStream;
