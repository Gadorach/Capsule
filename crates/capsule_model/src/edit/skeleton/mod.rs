//! Changes made to the joints of a model.

mod added_joint;
mod joint_edit;
mod part_edit;
mod whole_skeleton;

pub use added_joint::AddedJoint;
pub use joint_edit::JointEdit;
pub use part_edit::PartEdit;
pub use whole_skeleton::FIRST_ADDED_SLOT;
pub(super) use whole_skeleton::lay_joints;
