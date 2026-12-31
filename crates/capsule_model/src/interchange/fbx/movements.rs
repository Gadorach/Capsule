use glam::Vec3;

use super::{FbxBuilder, PropertyValue};
use crate::animation::FRAMES_PER_SECOND;
use crate::interchange::written::{JointFrames, MovedValue};
use crate::interchange::{NamedMovement, SceneExport};

/// Moments of the format in a second.
const MOMENTS_PER_SECOND: f64 = 46_186_158_000.0;
const CURVE_VERSION: i32 = 4008;
/// What says that a key goes straight to the next one.
const STRAIGHT: i32 = 4;
/// How a key leaves, which a straight one does not look at.
const LEAVING: [f32; 4] = [0.0; 4];
const AXES: [&str; 3] = ["d|X", "d|Y", "d|Z"];

impl FbxBuilder {
    /// Adds the movements, whose joints get keys wherever a straight line is not enough.
    pub(in crate::interchange) fn add_movements(&mut self, export: &SceneExport) {
        for movement in export.movements {
            let Some(piece) = export.scene.pieces.get(movement.piece) else {
                continue;
            };
            let joints = piece.skeleton.joints.iter().enumerate();
            let moved = joints.filter_map(|(position, joint)| {
                let number = self.joints.get(piece.first_joint + position).copied().flatten()?;
                let frames = JointFrames::all(movement, position, joint);
                (!frames.is_empty()).then_some((number, frames))
            });
            let moved: Vec<_> = moved.collect();
            if !moved.is_empty() {
                self.add_movement(movement, &moved);
            }
        }
    }

    fn add_movement(&mut self, movement: &NamedMovement, moved: &[(i64, Vec<JointFrames>)]) {
        let stack = self.object(["AnimationStack", "AnimStack"], &movement.name, "");
        let end = PropertyValue::Moment(moment(movement.animation.length / FRAMES_PER_SECOND));
        self.properties(
            stack.node,
            [
                ("LocalStart", PropertyValue::Moment(0)),
                ("LocalStop", end),
                ("ReferenceStart", PropertyValue::Moment(0)),
                ("ReferenceStop", end),
            ],
        );
        let layer = self.object(["AnimationLayer", "AnimLayer"], &movement.name, "");
        // The format wants a layer to have something in it.
        self.properties(layer.node, []);
        self.connect(layer.number, stack.number);
        for (joint, frames) in moved {
            for frames in frames {
                self.add_curves(layer.number, *joint, frames);
            }
        }
    }

    fn add_curves(&mut self, layer: i64, joint: i64, frames: &JointFrames) {
        let (name, property) = match frames.value {
            MovedValue::Translation => ("T", PropertyValue::TRANSLATION),
            MovedValue::Rotation => ("R", PropertyValue::ROTATION),
            MovedValue::Scale => ("S", PropertyValue::SCALE),
        };
        let written = |value: Vec3| match frames.value {
            MovedValue::Rotation => value.map(f32::to_degrees),
            MovedValue::Translation | MovedValue::Scale => value,
        };
        let keys = frames.needed();
        let moments: Vec<i64> = keys.iter().map(|key| moment(frames.moment(*key))).collect();
        let values: Vec<_> = keys.iter().map(|key| written(frames.frames[*key])).collect();
        let first = values.first().copied().unwrap_or_default();
        let node = self.object(["AnimationCurveNode", "AnimCurveNode"], name, "");
        let axes = AXES.into_iter().zip(first.to_array());
        self.properties(
            node.node,
            axes.map(|(axis, value)| (axis, PropertyValue::Number(value.into()))),
        );
        self.connect(node.number, layer);
        self.connect_property(node.number, joint, property);
        for (axis, name) in AXES.into_iter().enumerate() {
            let curve = self.object(["AnimationCurve", "AnimCurve"], "", "");
            self.add(curve.node, "Default", f64::from(first[axis]));
            self.add(curve.node, "KeyVer", CURVE_VERSION);
            self.add(curve.node, "KeyTime", moments.clone());
            let values: Vec<f32> = values.iter().map(|value| value[axis]).collect();
            self.add(curve.node, "KeyValueFloat", values);
            self.add(curve.node, "KeyAttrFlags", vec![STRAIGHT]);
            self.add(curve.node, "KeyAttrDataFloat", LEAVING.to_vec());
            let count = i32::try_from(moments.len()).unwrap_or(i32::MAX);
            self.add(curve.node, "KeyAttrRefCount", vec![count]);
            self.connect_property(curve.number, node.number, name);
        }
    }
}

/// A moment in seconds, in the unit of the format.
pub(super) fn moment(seconds: f32) -> i64 {
    (f64::from(seconds) * MOMENTS_PER_SECOND).round() as i64
}
