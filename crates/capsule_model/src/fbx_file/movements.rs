use glam::{Vec3, Vec4};
use ufbx::{AnimStack, BakeOpts, BakedVec3, bake_anim};

use super::node_place::NodePlace;
use super::reader::damaged;
use super::{FbxReader, numbers};
use crate::DecodeError;
use crate::animation::{FRAMES_PER_SECOND, Interpolation};
use crate::exchange::{ChannelKeys, CurveKey, ExchangeChannel, ExchangeMovement, KeyCurve};

/// What parts the name of a movement from the one of what makes it.
const NAME_SEPARATOR: char = '|';

impl FbxReader {
    pub(super) fn movements(&self) -> Result<Vec<ExchangeMovement>, DecodeError> {
        let stacks = self.scene.anim_stacks.into_iter();
        stacks.map(|stack| self.movement(stack)).collect()
    }

    fn movement(&self, stack: &AnimStack) -> Result<ExchangeMovement, DecodeError> {
        let options = BakeOpts {
            trim_start_time: true,
            resample_rate: FRAMES_PER_SECOND.into(),
            ..BakeOpts::default()
        };
        let baked = bake_anim(&self.scene, &stack.anim, options).map_err(damaged)?;
        let mut channels = Vec::new();
        for moved in &baked.nodes {
            let Some(source) = self.scene.nodes.get(moved.typed_id as usize) else {
                continue;
            };
            let Some(node) = self.nodes.position(source) else {
                continue;
            };
            let spaces = &self.nodes.spaces;
            let (space, parent) = (spaces.of(source), spaces.of_parent(source));
            let turns = moved.rotation_keys.iter().map(|key| {
                let turn = space.rotation(parent, numbers::rotation(key.value));
                curve_key(key.time, Vec4::from(turn))
            });
            let places = vectors(&moved.translation_keys, |place| parent.translation(place));
            let sizes = vectors(&moved.scale_keys, |size| space.scale(parent, size));
            let changes = [
                ChannelKeys::Translation(places),
                ChannelKeys::Rotation(linear(turns.collect())),
                ChannelKeys::Scale(sizes),
            ];
            channels.extend(changes.map(|keys| ExchangeChannel { node, keys }));
        }
        for (number, place) in &self.nodes.posed {
            if !baked.nodes.iter().any(|moved| moved.typed_id == *number) {
                channels.extend(self.still(*number, place));
            }
        }
        let name = stack.element.name.to_string();
        let short = name
            .rsplit_once(NAME_SEPARATOR)
            .map(|(_, short)| short.to_owned());
        Ok(ExchangeMovement {
            names: [Some(name), short].into_iter().flatten().collect(),
            span: [0.0, frames(baked.playback_duration)],
            channels,
        })
    }

    /// What keeps a node where the file stores it, which is not where it is at rest.
    fn still(&self, number: u32, place: &NodePlace) -> Vec<ExchangeChannel> {
        let source = self.scene.nodes.get(number as usize);
        let Some(node) = source.and_then(|source| self.nodes.position(source)) else {
            return Vec::new();
        };
        let turn = Vec4::from(place.rotation);
        let keys = [
            ChannelKeys::Translation(linear(vec![curve_key(0.0, place.translation)])),
            ChannelKeys::Rotation(linear(vec![curve_key(0.0, turn)])),
            ChannelKeys::Scale(linear(vec![curve_key(0.0, place.scale)])),
        ];
        keys.map(|keys| ExchangeChannel { node, keys }).into()
    }
}

/// The moment of a key, which the file counts in seconds.
fn frames(seconds: f64) -> f32 {
    seconds as f32 * FRAMES_PER_SECOND
}

fn curve_key<T: Default>(seconds: f64, value: T) -> CurveKey<T> {
    CurveKey {
        frame: frames(seconds),
        value,
        ..CurveKey::default()
    }
}

const fn linear<T>(keys: Vec<CurveKey<T>>) -> KeyCurve<T> {
    KeyCurve {
        keys,
        interpolation: Interpolation::Linear,
    }
}

fn vectors(keys: &[BakedVec3], change: impl Fn(Vec3) -> Vec3) -> KeyCurve<Vec3> {
    let keys = keys.iter();
    linear(
        keys.map(|key| curve_key(key.time, change(numbers::vector(key.value))))
            .collect(),
    )
}
