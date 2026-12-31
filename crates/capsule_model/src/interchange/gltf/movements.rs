use glam::Vec3;
use gltf::json::animation::{Channel, Interpolation, Property, Sampler, Target};
use gltf::json::validation::Checked::Valid;
use gltf::json::{Animation, Extras};

use super::nodes::index;
use super::{GltfBuilder, NumberUse};
use crate::interchange::SceneExport;
use crate::interchange::written::{JointFrames, MovedValue};

impl GltfBuilder {
    /// Adds the movements, whose joints get keys wherever a straight line is not enough.
    pub(in crate::interchange) fn add_movements(&mut self, export: &SceneExport) {
        for movement in export.movements {
            let mut animation = Animation {
                extensions: None,
                extras: Extras::default(),
                channels: Vec::new(),
                name: Some(movement.name.clone()),
                samplers: Vec::new(),
            };
            let Some(piece) = export.scene.pieces.get(movement.piece) else {
                continue;
            };
            for (position, joint) in piece.skeleton.joints.iter().enumerate() {
                let node = piece.first_joint + position;
                if export.left_out.contains(&node) {
                    continue;
                }
                for frames in JointFrames::all(movement, position, joint) {
                    // A movement of this format lasts until the last key of its joints.
                    let keys = if animation.channels.is_empty() {
                        frames.needed_and_last()
                    } else {
                        frames.needed()
                    };
                    self.add_channel(&mut animation, node, &frames, &keys);
                }
            }
            // A movement without any channel is not valid.
            if !animation.channels.is_empty() {
                self.root.push(animation);
            }
        }
    }

    fn add_channel(&mut self, animation: &mut Animation, node: usize, frames: &JointFrames, keys: &[usize]) {
        let moments: Vec<_> = keys.iter().map(|key| [frames.moment(*key)]).collect();
        let input = self.numbers(&moments, NumberUse::Moment);
        let values =
            |rows: &[Vec3]| -> Vec<[f32; 3]> { keys.iter().map(|key| rows[*key].to_array()).collect() };
        let (property, output) = match frames.value {
            MovedValue::Translation => (
                Property::Translation,
                self.numbers(&values(&frames.frames), NumberUse::Value),
            ),
            MovedValue::Scale => (
                Property::Scale,
                self.numbers(&values(&frames.frames), NumberUse::Value),
            ),
            MovedValue::Rotation => {
                let turns = frames.turns();
                let turns: Vec<_> = keys.iter().map(|key| turns[*key].to_array()).collect();
                (Property::Rotation, self.numbers(&turns, NumberUse::Value))
            }
        };
        let sampler = index(animation.samplers.len());
        animation.samplers.push(Sampler {
            extensions: None,
            extras: Extras::default(),
            input,
            interpolation: Valid(Interpolation::Linear),
            output,
        });
        animation.channels.push(Channel {
            sampler,
            target: Target {
                extensions: None,
                extras: Extras::default(),
                node: index(node),
                path: Valid(property),
            },
            extensions: None,
            extras: Extras::default(),
        });
    }
}
