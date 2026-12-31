//! What a battle is seen from.

mod asked_view;
mod battle_staging;
mod blow_camera;
mod camera_look;
mod camera_rig;
mod follow_camera;
mod orbit_camera;
mod path_camera;
mod path_sight;
mod roving;
mod seen_subject;
mod shot_camera;
mod sight;

pub use asked_view::AskedView;
pub use battle_staging::{BattleStaging, StagedBattle};
pub use blow_camera::{BlowCamera, ShownUnit};
pub use camera_look::CameraLook;
pub use camera_rig::CameraRig;
pub use follow_camera::{AimedPoint, CameraOrder, FollowCamera, FollowedUnit};
pub use orbit_camera::{OrbitCamera, OrbitOrder};
pub use path_camera::PathCamera;
pub use path_sight::PathSight;
pub use roving::{RovingCamera, RovingScene, RovingSubject};
pub use seen_subject::SeenSubject;
pub use shot_camera::{ShotCamera, ShownAct, ShownBody, ShownTarget};
