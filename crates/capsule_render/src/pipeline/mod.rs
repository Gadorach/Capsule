//! How the graphics card draws triangles.

mod binding_layouts;
mod pipeline_key;
mod pipeline_set;
mod pixel_format;
mod shade_pipeline;

pub(crate) use binding_layouts::{
    BindingLayouts, CAMERA_BINDING, INSTANCES_BINDING, JOINTS_BINDING, LIGHTING_BINDING,
    MATERIAL_UNIFORM_BINDING, sampler_binding, texture_binding,
};
pub(crate) use pipeline_key::PipelineKey;
pub(crate) use pipeline_set::{DEPTH_FORMAT, PipelineSet};
pub use pixel_format::PixelFormat;
pub(crate) use shade_pipeline::{Cover, SHADE_CORNERS, shade_pipeline};
