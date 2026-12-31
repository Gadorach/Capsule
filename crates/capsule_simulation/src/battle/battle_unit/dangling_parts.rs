use std::collections::BTreeMap;

use capsule_content::definition::borg::part::{DanglingPart, PartDefinition};
use glam::{Affine3A, Mat3A, Vec3A};

use crate::unit::{UnitPose, UnitProfile};

/// Slot of the root joint of a body.
const ROOT: usize = 0;

/// The parts of a unit that dangle from its body.
#[derive(Debug, Clone, Default)]
pub(super) struct DanglingParts {
    /// Where the end of each of them is, by name.
    ends: BTreeMap<String, Vec3A>,
}

impl DanglingParts {
    /// Lets a tick pass, and puts them at their places in the pose.
    pub(super) fn follow(&mut self, pose: &mut UnitPose, profile: &UnitProfile) {
        let parts = profile.borg.parts.iter();
        let dangling = parts.filter_map(|(name, part)| Some((name, part, part.dangles.as_ref()?)));
        for (name, part, dangles) in dangling {
            let holder = Holder::new(pose, part);
            let end = self.ends.entry(name.clone());
            let end = end.or_insert_with(|| holder.joint.transform_point3a(dangles.first_end.into()));
            *end = holder.next_end(dangles, *end);
            let axes = holder.axes(*end);
            pose.place_follower(&profile.skeleton, name, axes);
        }
    }

    /// Leaves them where the next pose puts them.
    pub(super) fn reset(&mut self) {
        self.ends.clear();
    }
}

/// What holds a part that dangles.
#[derive(Debug, Clone, Copy)]
struct Holder {
    joint: Affine3A,
    root: Mat3A,
    /// Place the part dangles from.
    start: Vec3A,
    /// Size of the unit.
    size: f32,
}

impl Holder {
    fn new(pose: &UnitPose, part: &PartDefinition) -> Self {
        let joint = pose.joint(Some(part.joint));
        Self {
            joint,
            root: pose.joint(Some(ROOT)).matrix3,
            start: joint.transform_point3a(part.translation.into()),
            size: pose.placement.matrix3.x_axis.length(),
        }
    }

    /// The axis the part turns around.
    fn hinge(&self) -> Vec3A {
        self.joint.matrix3.x_axis.normalize_or(Vec3A::X)
    }

    /// Where the end of the part goes in a tick.
    fn next_end(&self, dangles: &DanglingPart, end: Vec3A) -> Vec3A {
        let centre = self.joint.transform_point3a(dangles.centre.into());
        let pushed = end + self.root * Vec3A::from(dangles.push) - centre;
        let end = centre + pushed.clamp_length_max(dangles.reach * self.size);
        let way = (end - self.start).normalize_or(Vec3A::Y) * dangles.length * self.size;
        self.start + way.reject_from_normalized(self.hinge())
    }

    /// The axes of the part, the second one of which goes to its end.
    fn axes(&self, end: Vec3A) -> Affine3A {
        let hinge = self.hinge();
        let along = (end - self.start).normalize_or(Vec3A::Y);
        let across = hinge.cross(along).normalize_or(Vec3A::Z);
        Affine3A {
            matrix3: Mat3A::from_cols(along.cross(across), along, across) * self.size,
            translation: self.start,
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    const ROD: DanglingPart = DanglingPart {
        length: 30.0,
        first_end: [0.0, 40.0, 0.0],
        centre: [0.0, 40.0, 0.0],
        reach: 100.0,
        push: [2.0, -5.0, 0.0],
    };

    /// A unit twice as large as its model, which holds the part at 10 above the ground.
    fn holder() -> Holder {
        let joint = Affine3A::from_scale(Vec3::splat(2.0));
        Holder {
            joint,
            root: joint.matrix3,
            start: Vec3A::Y * 10.0,
            size: 2.0,
        }
    }

    #[test]
    fn a_part_falls_around_its_hinge() {
        let holder = holder();
        let mut end = Vec3A::new(0.0, 60.0, 30.0);
        for _ in 0..30 {
            let next = holder.next_end(&ROD, end);
            assert!(next.y <= end.y + 1e-3);
            end = next;
        }
        let way = end - holder.start;
        assert!(way.x.abs() < 1e-4 && way.y < 0.0);
        let along = holder.axes(end).matrix3.y_axis;
        assert!(along.abs_diff_eq(way.normalize() * 2.0, 1e-4));
    }

    #[test]
    fn the_end_of_a_part_stays_within_its_reach() {
        let holder = holder();
        let near = DanglingPart { reach: 5.0, ..ROD };
        let end = holder.next_end(&near, Vec3A::NEG_Y * 500.0);
        assert!(end.abs_diff_eq(holder.start + Vec3A::Y * 60.0, 1e-3));
    }
}
