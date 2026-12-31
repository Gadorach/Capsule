//! The joints of a part: where they are, and what follows them when they change.

mod baking;
mod carrying;
mod joint_place;
mod joint_placing;
mod joint_reach;
mod joint_target;

pub(crate) use baking::{keep_movement, tracks_through};
pub(crate) use carrying::carry;
pub use joint_place::JointPlace;
pub(crate) use joint_placing::{JointPlacing, rest_places};
pub use joint_reach::JointReach;
pub(crate) use joint_target::JointTarget;
