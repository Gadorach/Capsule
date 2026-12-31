use glam::{Vec3, Vec4};
use gltf::Animation;
use gltf::animation::Interpolation as GltfInterpolation;
use gltf::animation::util::ReadOutputs;

use super::GltfReader;
use crate::animation::{FRAMES_PER_SECOND, Interpolation};
use crate::exchange::{ChannelKeys, CurveKey, ExchangeChannel, ExchangeMovement, KeyCurve};

/// Values of a key that has slopes: the slope arriving, the value, the slope leaving.
const CURVE_VALUES: usize = 3;

impl GltfReader {
    pub(super) fn movements(&self) -> Vec<ExchangeMovement> {
        let animations = self.document.animations();
        animations.map(|animation| self.movement(&animation)).collect()
    }

    fn movement(&self, animation: &Animation) -> ExchangeMovement {
        let mut span: Option<[f32; 2]> = None;
        let mut channels = Vec::new();
        for channel in animation.channels() {
            let Some(node) = self.nodes.position(&channel.target().node()) else {
                continue;
            };
            let reader = channel.reader(|buffer| self.buffer(&buffer));
            let (Some(moments), Some(outputs)) = (reader.read_inputs(), reader.read_outputs()) else {
                continue;
            };
            let frames: Vec<f32> = moments.map(|moment| moment * FRAMES_PER_SECOND).collect();
            let (Some(&first), Some(&last)) = (frames.first(), frames.last()) else {
                continue;
            };
            let [start, end] = span.unwrap_or([first, last]);
            span = Some([start.min(first), end.max(last)]);
            let interpolation = channel.sampler().interpolation();
            let vectors = |values: Vec<Vec3>| curve(&frames, &values, interpolation);
            let keys = match outputs {
                ReadOutputs::Translations(values) => {
                    ChannelKeys::Translation(vectors(values.map(Vec3::from).collect()))
                }
                ReadOutputs::Scales(values) => ChannelKeys::Scale(vectors(values.map(Vec3::from).collect())),
                ReadOutputs::Rotations(values) => {
                    let values: Vec<_> = values.into_f32().map(Vec4::from).collect();
                    ChannelKeys::Rotation(curve(&frames, &values, interpolation))
                }
                ReadOutputs::MorphTargetWeights(_) => continue,
            };
            channels.push(ExchangeChannel { node, keys });
        }
        ExchangeMovement {
            names: animation.name().map(str::to_owned).into_iter().collect(),
            span: span.unwrap_or_default(),
            channels,
        }
    }
}

/// The keys of a channel, whose slopes are for a second in the file.
fn curve<T>(frames: &[f32], values: &[T], interpolation: GltfInterpolation) -> KeyCurve<T>
where
    T: Copy + Default + std::ops::Div<f32, Output = T>,
{
    let value = |index: usize| values.get(index).copied().unwrap_or_default();
    let keys = frames.iter().enumerate().map(|(index, &frame)| {
        if interpolation == GltfInterpolation::CubicSpline {
            let first = index * CURVE_VALUES;
            CurveKey {
                frame,
                arriving: value(first) / FRAMES_PER_SECOND,
                value: value(first + 1),
                leaving: value(first + 2) / FRAMES_PER_SECOND,
            }
        } else {
            CurveKey {
                frame,
                value: value(index),
                ..CurveKey::default()
            }
        }
    });
    KeyCurve {
        keys: keys.collect(),
        interpolation: match interpolation {
            GltfInterpolation::Step => Interpolation::Hold,
            GltfInterpolation::Linear => Interpolation::Linear,
            GltfInterpolation::CubicSpline => Interpolation::Curve,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slopes_of_a_curve_are_for_a_frame() {
        let values = [6.0, 1.0, 12.0, 0.0, 2.0, 0.0];
        let curve = curve(&[0.0, 60.0], &values, GltfInterpolation::CubicSpline);
        assert_eq!(curve.interpolation, Interpolation::Curve);
        let key = curve.keys[0];
        assert_eq!((key.arriving, key.value, key.leaving), (0.1, 1.0, 0.2));
        assert_eq!((curve.keys[1].frame, curve.keys[1].value), (60.0, 2.0));
    }
}
