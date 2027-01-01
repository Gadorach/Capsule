//! The follow camera also controls the heading given to screen scripts.
//! Keep all seats moving, even the views drawn by another computer.
mod camera_rig;
mod follow_camera;
mod seen_subject;
mod sight;

pub use camera_rig::CameraRig;
pub use follow_camera::{AimedPoint, CameraOrder, FollowCamera, FollowedUnit};
pub use seen_subject::SeenSubject;
