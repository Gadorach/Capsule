//! Decodes the game's model format into neutral data the renderer and the simulation can use.

pub mod animation;
pub mod collision;
pub mod edit;
#[cfg(not(target_os = "vita"))]
pub mod enlargement;
pub mod font;
pub mod hsd;
pub mod interchange;
pub mod light;
pub mod material;
pub mod mesh;
pub mod model;
pub mod motion;
pub mod polygon;
pub mod scene;
pub mod skeleton;
pub mod source;
pub mod text;
pub mod texture;
pub mod trail;

mod decode_error;
mod exchange;
mod fbx_file;
mod gltf_file;

pub use decode_error::DecodeError;
