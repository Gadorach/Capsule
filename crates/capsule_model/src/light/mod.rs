//! Lights stored with a model or a stage.

mod attenuation;
mod decode;
mod fog;
mod scene_light;

pub use attenuation::Attenuation;
pub(crate) use decode::decode_lights;
pub use fog::Fog;
pub use scene_light::{LightKind, SceneLight};
