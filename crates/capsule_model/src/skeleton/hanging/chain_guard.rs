use glam::{Vec3, Vec3A};

use crate::skeleton::Pose;

/// Something of the body that the ends of the joints of a chain stay out of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChainGuard {
    /// A ball around a place given along the axes of a joint.
    Ball {
        /// Slot of the joint.
        slot: usize,
        /// Place of its middle.
        centre: Vec3,
        /// Its radius.
        radius: f32,
    },
    /// A flat wall through a joint, only one side of which is free.
    Wall {
        /// Slot of the joint.
        slot: usize,
        /// Direction of the free side, along the axes of the joint.
        facing: Vec3,
    },
}

impl ChainGuard {
    /// The closest place out of it, `size` being the one of the model.
    pub(super) fn keep_out(&self, place: Vec3A, pose: &Pose, size: f32) -> Vec3A {
        match *self {
            Self::Ball { slot, centre, radius } => {
                let Some(joint) = pose.in_slot(slot) else {
                    return place;
                };
                let centre = joint.transform_point3a(centre.into());
                let way = place - centre;
                let radius = radius * size;
                if way.length() < radius {
                    centre + way.normalize_or(Vec3A::Z) * radius
                } else {
                    place
                }
            }
            Self::Wall { slot, facing } => {
                let Some(joint) = pose.in_slot(slot) else {
                    return place;
                };
                let facing = (joint.matrix3 * Vec3A::from(facing)).normalize_or(Vec3A::Z);
                let depth = (place - joint.translation).dot(facing);
                place - facing * depth.min(0.0)
            }
        }
    }
}
