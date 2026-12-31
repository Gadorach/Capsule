use capsule_model::light::Fog;
use glam::{Vec3, Vec4};

use super::{CameraView, Lighting, SceneInstance, TranslucentOrder};

/// Everything a frame shows.
#[derive(Debug, Clone)]
pub struct Scene<'a> {
    /// Where the scene is seen from.
    pub camera: CameraView,
    /// The lights.
    pub lighting: Lighting,
    /// The models.
    pub instances: Vec<SceneInstance<'a>>,
    /// In which order the surfaces that let see through them are drawn.
    pub translucent_order: TranslucentOrder,
    /// The haze.
    pub fog: Option<Fog>,
    /// Colour behind everything, or nothing to draw over the previous scene.
    pub background: Option<Vec3>,
    /// Colour and opacity of what covers the previous scene, under this one.
    pub shade: Option<Vec4>,
    /// Whether each colour is seen as its opposite, once everything is drawn.
    pub is_negative: bool,
}
