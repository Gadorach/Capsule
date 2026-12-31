use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{PortraitLight, PortraitPose};
use crate::definition::common::DefinitionId;

/// Pictures of the borgs, made from their models, that take the place of their icons.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PortraitDefinition {
    /// The rules of the battles the borgs act as in.
    pub rules: DefinitionId,
    /// Pixels for each unit of an icon, on each axis.
    pub density: f32,
    /// Units a borg can go beyond each side of its icon.
    pub margin: f32,
    /// What lights the borgs.
    pub light: PortraitLight,
    /// The borgs and how they pose, those that do not exist being left out.
    pub borgs: BTreeMap<DefinitionId, PortraitPose>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_borg_has_its_own_pose() {
        let text = r#"
            rules = "battle"
            density = 3
            margin = 8
            light = { ambient = [0.6, 0.6, 0.6], colour = [0.5, 0.5, 0.5], towards = [0, 1, 1] }

            [borgs]
            knight = { movement = "idle", tick = 5, turn = [20, -5, 0], focus = [0, 50, 0], distance = 500, size = 0.5, place = [10, 20] }
        "#;
        let portraits: PortraitDefinition = toml::from_str(text).expect("portraits");
        let id = "knight".parse().expect("a name");
        assert_eq!(portraits.borgs[&id].turn, [20.0, -5.0, 0.0]);
        assert_eq!(portraits.light.towards, [0.0, 1.0, 1.0]);
        assert_eq!((portraits.light.brightest, portraits.light.shine), (1.0, 1.0));
    }

    #[test]
    fn a_pose_can_change_what_is_seen_of_the_borg() {
        let text = r#"
            movement = "shot"
            movement_of = "squire"
            tick = 0
            speed = [-10, 5]
            turn = [0, 0, 0]
            focus = [0, 0, 0]
            distance = 500
            size = 1
            place = [0, 0]
            hidden = ["tail"]
            hidden_joints = [20]
            placed.drone = { turn = [0, 90, 0], place = [10, 20, 0] }
        "#;
        let pose: PortraitPose = toml::from_str(text).expect("a pose");
        assert_eq!(pose.movement_of, "squire".parse().ok());
        assert_eq!(pose.speed, [-10.0, 5.0]);
        assert_eq!(
            (pose.hidden, pose.hidden_joints),
            (vec!["tail".to_owned()], vec![20])
        );
        assert_eq!(pose.placed["drone"].place, [10.0, 20.0, 0.0]);
    }
}
