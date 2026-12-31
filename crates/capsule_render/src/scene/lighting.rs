use capsule_model::light::{LightKind, SceneLight};
use glam::Vec3;

/// The lights of a scene.
#[derive(Debug, Clone, PartialEq)]
pub struct Lighting {
    /// Light that comes from everywhere.
    pub ambient: Vec3,
    /// The other lights.
    pub lights: Vec<SceneLight>,
    /// Most light a surface can take, 1 leaving it at most as bright as its texture.
    pub brightest: f32,
    /// What multiplies the highlights that the lights leave on a surface.
    pub shine: f32,
}

impl Default for Lighting {
    fn default() -> Self {
        Self::new(&[])
    }
}

impl Lighting {
    /// Most light a surface can take on the original console.
    const BRIGHTEST_ON_CONSOLE: f32 = 1.0;
    /// Highlights as strong as the lights that leave them, as on the original console.
    const SHINE_ON_CONSOLE: f32 = 1.0;

    /// Sorts the lights stored with a model.
    #[must_use]
    pub fn new(lights: &[SceneLight]) -> Self {
        let (ambient, lights): (Vec<_>, Vec<_>) = lights
            .iter()
            .copied()
            .partition(|light| light.kind == LightKind::Ambient);
        Self {
            ambient: ambient.iter().map(|light| light.colour).sum(),
            lights,
            brightest: Self::BRIGHTEST_ON_CONSOLE,
            shine: Self::SHINE_ON_CONSOLE,
        }
    }
}
