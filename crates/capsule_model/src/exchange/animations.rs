use super::{ChannelKeys, ExchangeJoints, ExchangeMovement, ExchangeScene};
use crate::animation::{AnimationClip, AnimationSet, ClipKey, JointTracks};

impl ExchangeScene {
    /// Every movement, numbered in the order of the file and known by its names.
    ///
    /// A name that several movements have is the one of the first.
    pub(crate) fn animations(&self) -> AnimationSet {
        let joints = ExchangeJoints::new(&self.nodes);
        let mut set = AnimationSet::default();
        for (index, movement) in (0..=u8::MAX).zip(&self.movements) {
            let key = ClipKey { group: 0, index };
            for name in &movement.names {
                set.names.entry(name.clone()).or_insert(key);
            }
            set.clips.insert(key, movement.clip(&joints));
        }
        set
    }
}

impl ExchangeMovement {
    /// The movement as a clip that begins with the first key.
    pub(super) fn clip(&self, joints: &ExchangeJoints) -> AnimationClip {
        let [start, end] = self.span;
        let mut clip = AnimationClip {
            length: end - start,
            ..AnimationClip::default()
        };
        for channel in &self.channels {
            let Some(joint) = joints.place(channel.node) else {
                continue;
            };
            let tracks: &mut JointTracks = clip.tracks.entry(joint).or_default();
            match &channel.keys {
                ChannelKeys::Translation(curve) => tracks.translation = curve.track(start),
                ChannelKeys::Rotation(curve) => tracks.rotation = curve.angles(start),
                ChannelKeys::Scale(curve) => tracks.scale = curve.track(start),
            }
        }
        clip
    }
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec3};

    use super::*;
    use crate::animation::Interpolation;
    use crate::exchange::{CurveKey, ExchangeChannel, ExchangeNode, KeyCurve};

    fn movement(names: &[&str]) -> ExchangeMovement {
        let key = |frame, value| CurveKey {
            frame,
            value,
            ..CurveKey::default()
        };
        ExchangeMovement {
            names: names.iter().map(|&name| name.to_owned()).collect(),
            span: [10.0, 30.0],
            channels: vec![ExchangeChannel {
                node: 0,
                keys: ChannelKeys::Translation(KeyCurve {
                    keys: vec![key(10.0, Vec3::ZERO), key(30.0, Vec3::X)],
                    interpolation: Interpolation::Linear,
                }),
            }],
        }
    }

    #[test]
    fn a_movement_begins_with_its_first_key() {
        let scene = ExchangeScene {
            nodes: vec![ExchangeNode {
                name: None,
                parent: None,
                translation: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
                is_holder: false,
            }],
            movements: vec![movement(&["body|walk", "walk"]), movement(&["hat|walk", "walk"])],
            ..ExchangeScene::default()
        };
        let set = scene.animations();
        let key = |index| ClipKey { group: 0, index };
        assert_eq!((set.names["walk"], set.names["hat|walk"]), (key(0), key(1)));
        let clip = &set.clips[&key(0)];
        assert_eq!(clip.length, 20.0);
        let place = clip.tracks[&0].translation.sample(10.0, Vec3::ZERO);
        assert_eq!(place, Vec3::X * 0.5);
    }
}
