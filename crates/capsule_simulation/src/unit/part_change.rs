use capsule_script::convert::{number, whole_number};
use glam::Vec3;
use rhai::{Dynamic, INT, Map};

use super::triple::{list, size, sizes, triple};

/// Names of the values in the scripts.
const PART: &str = "part";
const JOINT: &str = "joint";
const JOINT_ROTATION: &str = "joint_rotation";
const TRANSLATION: &str = "translation";
const ROTATION: &str = "rotation";
const SIZE: &str = "size";
const VERTICAL_TURN: &str = "vertical_turn";
const OPACITY: &str = "opacity";
const LAG: &str = "lag";
const FRAME: &str = "frame";
const PACE: &str = "pace";
const PLACE: &str = "place";

const CHANGE: &str = "a part, a joint, a joint_rotation, a translation, a rotation, a size, a frame, a pace, a \
                      vertical_turn, an opacity, a lag or a place";
const POSITIVE: &str = "a number that is not negative";
const WORLD_PLACE: &str = "a vector";

/// What the routines of a borg change in a part of its body, nothing being what its definition says.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PartChange {
    /// Part of the model shown instead.
    pub part: Option<usize>,
    /// Joint that holds it instead.
    pub joint: Option<usize>,
    /// Angles around X, Y and Z this joint is turned by under it, in degrees.
    pub joint_rotation: Option<Vec3>,
    /// Position relative to the joint.
    pub translation: Option<Vec3>,
    /// Angles around X, Y and Z, in degrees.
    pub rotation: Option<Vec3>,
    /// What its size along each of its axes is multiplied by.
    pub size: Option<Vec3>,
    /// Angle the whole of it then turns by around the vertical line that goes through that joint, in degrees.
    pub vertical_turn: Option<f32>,
    /// How little it is seen through, 1 being not at all.
    pub opacity: Option<f32>,
    /// Share of the place it had at the last tick that it keeps, 0 going at once where its joint holds it.
    pub lag: Option<f32>,
    /// Frame of the movement its model keeps for it.
    pub frame: Option<f32>,
    /// Frames this movement goes on by in a tick.
    pub pace: Option<f32>,
    /// Position in the world, the part then turning with the world rather than with a joint.
    pub place: Option<Vec3>,
}

impl PartChange {
    /// Reads what a script gives.
    pub(super) fn read(value: &Dynamic) -> Result<Self, &'static str> {
        let values = value.as_map_ref().map_err(|_| CHANGE)?;
        let mut change = Self::default();
        for (name, value) in values.iter() {
            match name.as_str() {
                PART => change.part = Some(position(value)?),
                JOINT => change.joint = Some(position(value)?),
                JOINT_ROTATION => change.joint_rotation = Some(triple(value)?),
                TRANSLATION => change.translation = Some(triple(value)?),
                ROTATION => change.rotation = Some(triple(value)?),
                SIZE => change.size = Some(sizes(value)?),
                VERTICAL_TURN => change.vertical_turn = Some(number(value)?),
                OPACITY => change.opacity = Some(number(value)?),
                LAG => change.lag = Some(number(value)?),
                FRAME => change.frame = Some(number(value)?),
                PACE => change.pace = Some(number(value)?),
                PLACE => change.place = Some(value.clone().try_cast().ok_or(WORLD_PLACE)?),
                _ => return Err(CHANGE),
            }
        }
        Ok(change)
    }

    /// What the scripts read.
    pub(super) fn to_dynamic(self) -> Dynamic {
        let position = |value: Option<usize>| value.and_then(|value| INT::try_from(value).ok());
        let values = [
            (PART, position(self.part).map(Dynamic::from_int)),
            (JOINT, position(self.joint).map(Dynamic::from_int)),
            (JOINT_ROTATION, self.joint_rotation.map(list)),
            (TRANSLATION, self.translation.map(list)),
            (ROTATION, self.rotation.map(list)),
            (SIZE, self.size.map(size)),
            (VERTICAL_TURN, self.vertical_turn.map(Dynamic::from_float)),
            (OPACITY, self.opacity.map(Dynamic::from_float)),
            (LAG, self.lag.map(Dynamic::from_float)),
            (FRAME, self.frame.map(Dynamic::from)),
            (PACE, self.pace.map(Dynamic::from)),
            (PLACE, self.place.map(Dynamic::from)),
        ];
        let values = values.into_iter();
        let changed: Map = values
            .filter_map(|(name, value)| Some((name.into(), value?)))
            .collect();
        changed.into()
    }
}

fn position(value: &Dynamic) -> Result<usize, &'static str> {
    usize::try_from(whole_number(value)?).map_err(|_| POSITIVE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evaluated(text: &str) -> Dynamic {
        rhai::Engine::new().eval(text).expect("a valid expression")
    }

    #[test]
    fn a_script_reads_back_what_it_has_changed() {
        let text = "#{
            joint: 7, joint_rotation: [15, 0, 0], rotation: [0, 90.0, -1], size: 0.5, frame: 1, pace: 2,
            vertical_turn: 90, opacity: 0.5, lag: 0.25
        }";
        let change = PartChange::read(&evaluated(text)).expect("a change");
        let expected = PartChange {
            joint: Some(7),
            joint_rotation: Some(Vec3::new(15.0, 0.0, 0.0)),
            rotation: Some(Vec3::new(0.0, 90.0, -1.0)),
            size: Some(Vec3::splat(0.5)),
            vertical_turn: Some(90.0),
            opacity: Some(0.5),
            lag: Some(0.25),
            frame: Some(1.0),
            pace: Some(2.0),
            ..PartChange::default()
        };
        assert_eq!(change, expected);
        assert_eq!(PartChange::read(&change.to_dynamic()), Ok(expected));
    }

    #[test]
    fn a_part_can_grow_along_one_axis_only() {
        let change = PartChange::read(&evaluated("#{ size: [1, 1, 0.5] }")).expect("a change");
        assert_eq!(change.size, Some(Vec3::new(1.0, 1.0, 0.5)));
    }

    #[test]
    fn a_script_cannot_change_anything_else() {
        for text in ["#{ colour: 1 }", "#{ joint: -1 }", "#{ rotation: [1, 2] }", "7"] {
            assert!(PartChange::read(&evaluated(text)).is_err(), "{text}");
        }
    }
}
