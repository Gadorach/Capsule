use std::collections::BTreeMap;

use capsule_content::definition::borg::part::{FollowingPart, PartDefinition};
use glam::{Quat, Vec3};

use super::following_place::FollowingPlace;
use crate::unit::{UnitPose, UnitProfile};

/// The parts of a unit that float after its body.
#[derive(Debug, Clone, Default)]
pub(super) struct FollowingParts {
    /// Where each of them is, by name.
    places: BTreeMap<String, FollowingPlace>,
    /// Ticks they have followed the body for.
    ticks: f32,
}

impl FollowingParts {
    /// Lets a tick pass unless a hit stops the unit, and puts them at their places in the pose.
    pub(super) fn follow(&mut self, pose: &mut UnitPose, profile: &UnitProfile, is_stopped: bool) {
        let parts = profile.borg.parts.iter();
        let followers = parts.filter_map(|(name, part)| Some((name, part, part.follows.as_ref()?)));
        for (name, part, follows) in followers {
            let goal = self.goal(name, pose, part, follows);
            let facing = pose.placement.transform_vector3(Vec3::Z);
            let place = self.places.entry(name.clone());
            let place = place
                .or_insert_with(|| FollowingPlace::new(goal, libm::atan2f(facing.x, facing.z).to_degrees()));
            if !is_stopped {
                place.follow(follows, goal);
            }
            let axes = place.axes(follows, &pose.placement);
            pose.place_follower(&profile.skeleton, name, axes);
        }
        if !is_stopped {
            self.ticks += 1.0;
        }
    }

    /// The place a part goes to.
    fn goal(&self, name: &str, pose: &UnitPose, part: &PartDefinition, follows: &FollowingPart) -> Vec3 {
        let joint = pose.joint(Some(part.joint));
        let turn = Quat::from_rotation_y((follows.circling * self.ticks).to_radians());
        let beside = joint.transform_point3(turn * Vec3::from(part.translation));
        let Some(leash) = follows.leash else {
            return beside;
        };
        let place = |name: &str| self.places.get(name).map(|place| place.goal);
        let holder = follows.behind.as_deref().and_then(place).unwrap_or(beside);
        let way = place(name).unwrap_or(holder) - holder;
        holder + way.clamp_length_max(leash * pose.placement.matrix3.x_axis.length())
    }

    /// Leaves them where the next pose puts them.
    pub(super) fn reset(&mut self) {
        self.places.clear();
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::borg::part::FollowingPart;
    use glam::Affine3A;

    use super::*;

    const HALF: FollowingPart = FollowingPart {
        share: 0.5,
        circling: 0.0,
        turning: None,
        sway: 0.0,
        sway_step: 0.0,
        leash: None,
        behind: None,
    };

    fn held(translation: [f32; 3]) -> PartDefinition {
        let text = format!("part = 1\njoint = 1\ntranslation = {translation:?}");
        toml::from_str(&text).expect("a part")
    }

    #[test]
    fn a_part_goes_a_share_of_the_way_to_its_place_and_sways() {
        let mut place = FollowingPlace::new(Vec3::ZERO, 0.0);
        let sways = FollowingPart {
            sway: 3.0,
            sway_step: 90.0,
            ..HALF
        };
        place.follow(&sways, Vec3::X * 8.0);
        let axes = place.axes(&sways, &Affine3A::from_scale(Vec3::splat(2.0)));
        assert!(
            axes.transform_point3(Vec3::Z)
                .abs_diff_eq(Vec3::new(4.0, 6.0, 2.0), 1e-5)
        );
    }

    #[test]
    fn a_part_turns_by_itself_or_with_the_body() {
        let mut place = FollowingPlace::new(Vec3::ZERO, 90.0);
        let turns = FollowingPart {
            turning: Some(90.0),
            ..HALF
        };
        place.follow(&turns, Vec3::ZERO);
        let ahead = |part| place.axes(part, &Affine3A::IDENTITY).transform_vector3(Vec3::Z);
        assert!(ahead(&turns).abs_diff_eq(Vec3::NEG_Z, 1e-5));
        assert_eq!(ahead(&HALF), Vec3::Z);
    }

    #[test]
    fn a_place_turns_around_its_joint_unless_it_is_on_a_leash() {
        let circles = FollowingPart {
            circling: 90.0,
            ..HALF
        };
        let parts = FollowingParts {
            ticks: 1.0,
            places: BTreeMap::from([("tail".to_owned(), FollowingPlace::new(Vec3::X * 9.0, 0.0))]),
        };
        let pose = UnitPose::default();
        let goal = |name, part: &FollowingPart| parts.goal(name, &pose, &held([0.0, 1.0, 1.0]), part);
        assert!(goal("blade", &circles).abs_diff_eq(Vec3::new(1.0, 1.0, 0.0), 1e-5));
        let leashed = FollowingPart {
            leash: Some(4.0),
            ..HALF
        };
        let way = goal("tail", &leashed) - Vec3::new(0.0, 1.0, 1.0);
        assert!((way.length() - 4.0).abs() < 1e-4);
        let behind = FollowingPart {
            behind: Some("tail".to_owned()),
            ..leashed
        };
        assert_eq!(goal("tip", &behind), Vec3::X * 9.0);
    }
}
