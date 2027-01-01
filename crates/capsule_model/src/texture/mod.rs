//! Textures, decoded to plain RGBA.

mod compressed_block;
mod decode;
mod encode;
mod packed_channel;
mod palette;
mod picture_file;
mod picture_image;
pub(crate) mod pixel;
mod spread_colours;
mod stored_image;
mod texture_image;
mod texture_wrap;

pub(crate) use decode::{compressed_image, decode};
pub(crate) use encode::encode;
pub(crate) use packed_channel::PackedChannel;
pub use picture_file::PictureFile;
pub use spread_colours::spread_colours;
pub use texture_image::TextureImage;
pub use texture_wrap::TextureWrap;
