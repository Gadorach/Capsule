use capsule_disc::bytes::OutOfBounds;
use glam::Vec3;

use super::{Attenuation, LightKind, SceneLight};
use crate::hsd::Archive;

const SCENE_LIGHTS: usize = 0x08;
const LIGHT_NEXT: usize = 0x04;
const LIGHT_FLAGS: usize = 0x08;
const LIGHT_HAS_COEFFICIENTS: usize = 0x0a;
const LIGHT_COLOUR: usize = 0x0c;
const LIGHT_POSITION: usize = 0x10;
const LIGHT_INTEREST: usize = 0x14;
const LIGHT_ATTENUATION: usize = 0x18;
const PLACE_POSITION: usize = 0x04;

const KIND_MASK: u16 = 0x3;
const KIND_DIRECTIONAL: u16 = 1;
const KIND_POINT: u16 = 2;
const KIND_SPOT: u16 = 3;
const FLAG_SPECULAR: u16 = 0x08;
const FLAG_HIDDEN: u16 = 0x20;

const COEFFICIENTS_DISTANCE: usize = 0x0c;
const SPOT_CONE_FUNCTION: usize = 0x04;
const SPOT_DISTANCE: usize = 0x08;
const DISTANCE_REFERENCE: usize = 0x04;
const DISTANCE_FUNCTION: usize = 0x08;

/// Decodes the lights of the scene stored at `scene`.
pub(crate) fn decode_lights(archive: &Archive, scene: usize) -> Result<Vec<SceneLight>, OutOfBounds> {
    let mut lights = Vec::new();
    let Some(lists) = archive.pointer(scene + SCENE_LIGHTS) else {
        return Ok(lights);
    };
    for list in archive.pointer_array(lists) {
        let mut next = archive.pointer(list);
        while let Some(light) = next {
            if archive.data().u16(light + LIGHT_FLAGS)? & FLAG_HIDDEN == 0 {
                lights.push(decode_light(archive, light)?);
            }
            next = archive.pointer(light + LIGHT_NEXT);
        }
    }
    Ok(lights)
}

fn decode_light(archive: &Archive, light: usize) -> Result<SceneLight, OutOfBounds> {
    let data = archive.data();
    let place = |field: usize| match archive.pointer(light + field) {
        Some(place) => data.vector3(place + PLACE_POSITION).map(Vec3::from_array),
        None => Ok(Vec3::ZERO),
    };
    let flags = data.u16(light + LIGHT_FLAGS)?;
    let kind = flags & KIND_MASK;
    let position = place(LIGHT_POSITION)?;
    let attenuation = decode_attenuation(archive, light, kind)?;
    let [red, green, blue, _] = data.u32(light + LIGHT_COLOUR)?.to_be_bytes();
    Ok(SceneLight {
        colour: Vec3::new(red.into(), green.into(), blue.into()) / f32::from(u8::MAX),
        kind: match kind {
            KIND_DIRECTIONAL => LightKind::Directional {
                towards: position.normalize_or(Vec3::Y),
            },
            KIND_POINT => LightKind::Point {
                position,
                attenuation,
            },
            KIND_SPOT => LightKind::Spot {
                position,
                direction: (place(LIGHT_INTEREST)? - position).normalize_or(Vec3::NEG_Y),
                attenuation,
            },
            _ => LightKind::Ambient,
        },
        has_specular: flags & FLAG_SPECULAR != 0,
    })
}

fn decode_attenuation(archive: &Archive, light: usize, kind: u16) -> Result<Attenuation, OutOfBounds> {
    let data = archive.data();
    let Some(settings) = archive.pointer(light + LIGHT_ATTENUATION) else {
        return Ok(Attenuation::NONE);
    };
    if data.u16(light + LIGHT_HAS_COEFFICIENTS)? != 0 {
        return Ok(Attenuation {
            angle: data.vector3(settings)?.into(),
            distance: data.vector3(settings + COEFFICIENTS_DISTANCE)?.into(),
        });
    }
    let distance = |start: usize| {
        Ok(Attenuation::distance_curve(
            data.f32(start + DISTANCE_REFERENCE)?,
            data.f32(start)?,
            data.u32(start + DISTANCE_FUNCTION)?,
        ))
    };
    match kind {
        KIND_POINT => Ok(Attenuation {
            angle: Vec3::X,
            distance: distance(settings)?,
        }),
        KIND_SPOT => Ok(Attenuation {
            angle: Attenuation::cone_curve(data.f32(settings)?, data.u32(settings + SPOT_CONE_FUNCTION)?),
            distance: distance(settings + SPOT_DISTANCE)?,
        }),
        _ => Ok(Attenuation::NONE),
    }
}
