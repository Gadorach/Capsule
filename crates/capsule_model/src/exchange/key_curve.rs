use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3, Vec4};

use crate::animation::{Interpolation, Keyframe, Track, VectorTrack};
use crate::skeleton::Joint;

/// A value at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct CurveKey<T> {
    /// The moment, in frames.
    pub(crate) frame: f32,
    /// The value.
    pub(crate) value: T,
    /// Slope of the curve arriving at the key, per frame.
    pub(crate) arriving: T,
    /// Slope of the curve leaving the key, per frame.
    pub(crate) leaving: T,
}

/// The changes of a value, keys in chronological order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct KeyCurve<T> {
    /// The keys.
    pub(crate) keys: Vec<CurveKey<T>>,
    /// How the value travels from each key to the next.
    pub(crate) interpolation: Interpolation,
}

impl KeyCurve<Vec3> {
    /// The curve as tracks that begin at `start`.
    pub(super) fn track(&self, start: f32) -> VectorTrack {
        VectorTrack {
            axes: std::array::from_fn(|axis| Track {
                keys: (self.keys.iter())
                    .map(|key| Keyframe {
                        frame: key.frame - start,
                        value: key.value[axis],
                        arriving: key.arriving[axis],
                        leaving: key.leaving[axis],
                        interpolation: self.interpolation,
                    })
                    .collect(),
            }),
        }
    }
}

impl KeyCurve<Vec4> {
    /// The rotations as angles, with a key at each frame: angles between two far keys would take another way.
    pub(super) fn angles(&self, start: f32) -> VectorTrack {
        let mut track = VectorTrack::default();
        let mut previous = None;
        let holds = self.interpolation == Interpolation::Hold;
        for frame in self.angle_frames(holds) {
            let turned = Joint::angles(Quat::from_vec4(self.rotation(frame)).normalize());
            let nearest = previous.map_or(turned, |previous| nearest_angles(turned, previous));
            previous = Some(nearest);
            for (axis, track) in track.axes.iter_mut().enumerate() {
                track.keys.push(Keyframe {
                    frame: frame - start,
                    value: nearest[axis],
                    arriving: 0.0,
                    leaving: 0.0,
                    interpolation: if holds {
                        Interpolation::Hold
                    } else {
                        Interpolation::Linear
                    },
                });
            }
        }
        track
    }

    fn angle_frames(&self, holds: bool) -> Vec<f32> {
        if holds {
            return self.keys.iter().map(|key| key.frame).collect();
        }
        let (Some(first), Some(last)) = (self.keys.first(), self.keys.last()) else {
            return Vec::new();
        };
        let steps = (last.frame - first.frame).ceil().max(0.0) as usize;
        let frames = (0..=steps).map(|step| (first.frame + step as f32).min(last.frame));
        frames.collect()
    }

    fn rotation(&self, frame: f32) -> Vec4 {
        let following = self.keys.partition_point(|key| key.frame <= frame);
        let start = &self.keys[following.saturating_sub(1)];
        let Some(end) = self.keys.get(following).filter(|_| following > 0) else {
            return start.value;
        };
        let duration = end.frame - start.frame;
        let progress = (frame - start.frame) / duration;
        match self.interpolation {
            Interpolation::Hold => start.value,
            Interpolation::Linear => {
                let [from, to] = [start, end].map(|key| Quat::from_vec4(key.value));
                Vec4::from(from.slerp(to, progress))
            }
            Interpolation::Curve => {
                let (squared, cubed) = (progress.powi(2), progress.powi(3));
                let end_weight = 3.0 * squared - 2.0 * cubed;
                start.value * (1.0 - end_weight)
                    + end.value * end_weight
                    + start.leaving * ((cubed - 2.0 * squared + progress) * duration)
                    + end.arriving * ((cubed - squared) * duration)
            }
        }
    }
}

/// The same rotation as `turned`, with the angles nearest to `previous`.
fn nearest_angles(turned: Vec3, previous: Vec3) -> Vec3 {
    let unwound = |angles: Vec3| angles - ((angles - previous) / TAU).round() * TAU;
    let same = unwound(turned);
    let flipped = unwound(Vec3::new(turned.x + PI, PI - turned.y, turned.z + PI));
    if flipped.distance_squared(previous) < same.distance_squared(previous) {
        flipped
    } else {
        same
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_turn_is_followed_without_a_jump() {
        let quarter = |turns: f32| Vec4::from(Quat::from_rotation_y(turns * PI / 2.0));
        let keys = (0..5).map(|turns| CurveKey {
            frame: turns as f32 * 10.0 + 5.0,
            value: quarter(turns as f32),
            ..CurveKey::default()
        });
        let curve = KeyCurve {
            keys: keys.collect(),
            interpolation: Interpolation::Linear,
        };
        let track = curve.angles(5.0);
        for frame in 0..=80 {
            let frame = frame as f32 / 2.0;
            let rotation = Joint::rotation(track.sample(frame, Vec3::ZERO));
            let expected = Quat::from_rotation_y(frame / 40.0 * TAU);
            assert!(rotation.dot(expected).abs() > 0.9999, "at {frame}: {rotation}");
        }
    }

    #[test]
    fn a_curve_without_keys_moves_nothing() {
        let curve = KeyCurve {
            keys: Vec::new(),
            interpolation: Interpolation::Linear,
        };
        assert_eq!(curve.angles(0.0), VectorTrack::default());
    }
}
