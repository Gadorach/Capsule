use glam::Vec3;

use super::Attenuation;

/// How a light shines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LightKind {
    /// Everywhere equally.
    Ambient,
    /// From infinitely far away.
    Directional {
        /// Direction towards the light.
        towards: Vec3,
    },
    /// From one place.
    Point {
        /// Place of the light.
        position: Vec3,
        /// How the light weakens.
        attenuation: Attenuation,
    },
    /// From one place, as a cone.
    Spot {
        /// Place of the light.
        position: Vec3,
        /// Direction the cone points to.
        direction: Vec3,
        /// How the light weakens.
        attenuation: Attenuation,
    },
}

/// A light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SceneLight {
    /// Colour.
    pub colour: Vec3,
    /// How the light shines.
    pub kind: LightKind,
    /// Whether the light creates highlights.
    pub has_specular: bool,
}
