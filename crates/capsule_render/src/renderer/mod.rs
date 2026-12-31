//! Turns scenes into pictures.

mod camera_uniform;
mod changed_vertices;
mod frame_attachments;
mod frame_bindings;
mod instance_draw;
mod instance_uniform;
mod lighting_uniform;
mod scene_renderer;

pub use crate::pipeline::PixelFormat;
pub use scene_renderer::{DrawTarget, SceneRenderer};
