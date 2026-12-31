//! Decodes the pictures of an MPEG-1 stream.
//!
//! The films of the disc keep the average level of their blocks more finely than the standard,
//! which their maker writes in the free parts of the stream.

mod bits;
mod block;
mod codes;
mod frame;
mod header;
mod picture_error;
mod section_reader;
mod slice;
mod video_decoder;

pub use frame::{FilmFrame, Plane};
pub use picture_error::PictureError;
pub use video_decoder::VideoDecoder;
