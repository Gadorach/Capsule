use capsule_content::definition::LandingDefinition;
use capsule_content::definition::borg::{BodyDefinition, FeetDefinition};

use super::{FeetState, UnitPose};

/// How high over its place the feet of a unit in the air are, which is how early it lands.
pub(crate) struct FeetLift<'a> {
    pub(crate) rules: LandingDefinition,
    pub(crate) feet: &'a FeetDefinition,
    /// The body of the unit, as large as it is.
    pub(crate) body: &'a BodyDefinition,
    /// What the sequence of its legs says.
    pub(crate) state: FeetState,
}

impl FeetLift<'_> {
    /// The height in a pose, the unit being at the height `place`.
    pub(crate) fn in_pose(&self, pose: &UnitPose, place: f32) -> f32 {
        let height = |joint: usize| pose.joint(Some(joint)).translation.y - place;
        let of_pose = || {
            let hips = height(self.feet.hip_joint) - self.body.hip_height * self.rules.hips;
            let head = self.body.head_joint.map(|head| height(head) * self.rules.head);
            let soles = self.feet.legs.iter();
            let soles = soles.map(|leg| height(leg.foot) - self.body.ankle_height);
            let lowest = soles.chain(head).fold(hips, f32::min);
            (lowest * self.rules.share).max(0.0)
        };
        self.state.height(self.body.scale, of_pose)
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::borg::sequence::FeetHeight;
    use capsule_content::definition::borg::{CarryRule, LegDefinition};
    use capsule_model::skeleton::{Joint, Pose, PoseRequest, Skeleton};
    use glam::{Affine3A, Vec3};

    use super::*;

    const RULES: LandingDefinition = LandingDefinition {
        share: 0.5,
        hips: 0.5,
        head: 0.25,
    };
    const PLACE: f32 = 1000.0;
    const HIPS: usize = 1;
    const HEAD: usize = 2;
    const FEET: [usize; 2] = [3, 4];

    fn body(scale: f32) -> BodyDefinition {
        BodyDefinition {
            bulk: 1.0,
            width: 40.0,
            scale: 1.0,
            sizes: None,
            height: 200.0,
            hip_height: 100.0,
            ankle_height: 10.0,
            centre_height: 100.0,
            head_joint: Some(HEAD),
            trunk_joint: None,
            middle_joint: None,
            foot_radius: 5.0,
            foot_height: 0.0,
            step_height: 40.0,
            weight: 100.0,
            maximum_slope: 50.0,
            edge_slope: 30.0,
            support: None,
            carries: CarryRule::Never,
        }
        .of_size(scale)
    }

    /// The height of the feet of a unit whose hips, head and feet are at some heights over its place.
    fn lift(heights: [f32; 4], scale: f32, step: Option<FeetHeight>) -> f32 {
        let joints = [0.0].into_iter().chain(heights).map(|height| Joint {
            parent: None,
            part: 0,
            translation: Vec3::Y * (PLACE + height),
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        });
        let joints: Vec<_> = joints.collect();
        let skeleton = Skeleton {
            slots: (0..joints.len()).collect(),
            joints,
        };
        let pose = UnitPose {
            pose: Pose::new(&PoseRequest {
                skeleton: &skeleton,
                layers: &[],
                attachments: &[],
                turns: &[],
                sizes: &[],
                shifts: &[],
                moves_root: true,
            }),
            ..UnitPose::default()
        };
        let mut state = FeetState::default();
        step.into_iter().for_each(|step| state.follow(step));
        let feet = FeetDefinition {
            legs: FEET
                .map(|foot| LegDefinition {
                    thigh: HIPS,
                    knee: HIPS,
                    foot,
                })
                .to_vec(),
            hip_joint: HIPS,
            lands: true,
        };
        FeetLift {
            rules: RULES,
            feet: &feet,
            body: &body(scale),
            state,
        }
        .in_pose(&pose, PLACE)
    }

    #[test]
    fn a_unit_lands_on_its_lowest_foot() {
        assert_eq!(lift([120.0, 200.0, 40.0, 30.0], 1.0, None), 10.0);
        // The feet of a larger unit are thicker.
        assert_eq!(lift([120.0, 200.0, 40.0, 30.0], 2.0, None), 5.0);
    }

    #[test]
    fn feet_that_are_very_high_leave_room_for_the_rest_of_the_body() {
        // The hips are 70 above half of their usual height, and a quarter of the height of the head is 60.
        assert_eq!(lift([120.0, 400.0, 90.0, 150.0], 1.0, None), 35.0);
        assert_eq!(lift([120.0, 240.0, 90.0, 150.0], 1.0, None), 30.0);
    }

    #[test]
    fn feet_under_the_place_of_the_unit_do_not_lift_it() {
        assert_eq!(lift([120.0, 200.0, 5.0, 60.0], 1.0, None), 0.0);
    }

    #[test]
    fn a_step_can_give_the_height_of_the_feet() {
        let heights = [120.0, 200.0, 40.0, 30.0];
        assert_eq!(lift(heights, 2.0, Some(FeetHeight::Fixed(55.0))), 110.0);
        assert_eq!(lift(heights, 1.0, Some(FeetHeight::Fixed(0.0))), 0.0);
        assert_eq!(lift(heights, 1.0, Some(FeetHeight::Share(0.5))), 5.0);
    }
}
