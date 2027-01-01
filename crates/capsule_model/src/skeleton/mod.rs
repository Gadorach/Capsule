//! Joints, and how a clip moves them.

mod attachment;
mod body_pose;
mod clip_moment;
mod decode;
mod encode;
pub mod hanging;
mod held_part;
mod joint;
mod joint_shift;
mod joint_size;
mod joint_transform;
mod joint_turn;
mod limb;
mod part_copy;
mod pose;
mod pose_layer;
mod rotation;
#[expect(clippy::module_inception, reason = "the type the module is about")]
mod skeleton;
mod skinned_joint;

pub use attachment::Attachment;
pub use body_pose::BodyPose;
pub use clip_moment::ClipMoment;
pub(crate) use decode::{JOINT_CHILD, JOINT_FLAGS, JOINT_NEXT, SkeletonDecoder, joint_slots};
pub(crate) use encode::{encode_inverse_bind, encode_joint, link_joints, set_joint_flags};
pub use held_part::HeldPart;
pub use joint::Joint;
pub use joint_shift::JointShift;
pub use joint_size::JointSize;
use joint_transform::JointTransform;
pub use joint_turn::JointTurn;
pub use limb::Limb;
pub use part_copy::PartCopy;
pub use pose::{Pose, PoseRequest};
pub use pose_layer::PoseLayer;
pub use rotation::compose;
pub use skeleton::Skeleton;
pub use skinned_joint::SkinnedJoint;
