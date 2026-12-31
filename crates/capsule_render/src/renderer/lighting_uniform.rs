use bytemuck::{Pod, Zeroable};
use capsule_model::light::{Attenuation, LightKind, SceneLight};
use glam::Vec3;

use crate::scene::Lighting;

/// Most lights a scene can have, as on the original console.
const MAXIMUM_LIGHTS: usize = 8;

const DIRECTIONAL: u32 = 0;
const PLACED: u32 = 1;

/// A light as the graphics card reads it.
#[derive(Debug, Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
struct LightUniform {
    colour: [f32; 3],
    kind: u32,
    position: [f32; 3],
    has_specular: u32,
    direction: [f32; 4],
    angle_attenuation: [f32; 4],
    distance_attenuation: [f32; 4],
}

/// The lights of a scene as the graphics card reads them.
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct LightingUniform {
    ambient: [f32; 3],
    count: u32,
    brightest: f32,
    shine: f32,
    padding: [u32; 2],
    lights: [LightUniform; MAXIMUM_LIGHTS],
}

impl From<&Lighting> for LightingUniform {
    fn from(lighting: &Lighting) -> Self {
        let mut lights = [LightUniform::default(); MAXIMUM_LIGHTS];
        for (uniform, light) in lights.iter_mut().zip(&lighting.lights) {
            *uniform = light.into();
        }
        Self {
            ambient: lighting.ambient.into(),
            count: lighting.lights.len().min(MAXIMUM_LIGHTS) as u32,
            brightest: lighting.brightest,
            shine: lighting.shine,
            padding: [0; 2],
            lights,
        }
    }
}

impl From<&SceneLight> for LightUniform {
    fn from(light: &SceneLight) -> Self {
        let (kind, position, direction, attenuation) = match light.kind {
            // An ambient light has no place: `Lighting` keeps it apart.
            LightKind::Ambient => (DIRECTIONAL, Vec3::ZERO, Vec3::ZERO, Attenuation::NONE),
            LightKind::Directional { towards } => (DIRECTIONAL, towards, Vec3::ZERO, Attenuation::NONE),
            LightKind::Point {
                position,
                attenuation,
            } => (PLACED, position, Vec3::ZERO, attenuation),
            LightKind::Spot {
                position,
                direction,
                attenuation,
            } => (PLACED, position, direction, attenuation),
        };
        Self {
            colour: light.colour.into(),
            kind,
            position: position.into(),
            has_specular: light.has_specular.into(),
            direction: direction.extend(0.0).into(),
            angle_attenuation: attenuation.angle.extend(0.0).into(),
            distance_attenuation: attenuation.distance.extend(0.0).into(),
        }
    }
}
