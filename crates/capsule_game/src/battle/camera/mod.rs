//! What a battle is seen from.

mod asked_view;
mod battle_staging;
mod blow_camera;
mod camera_look;
mod orbit_camera;
mod path_camera;
mod path_sight;
mod shot_camera;

pub use asked_view::AskedView;
pub use battle_staging::{BattleStaging, StagedBattle};
pub use blow_camera::{BlowCamera, ShownUnit};
pub use camera_look::CameraLook;
pub use capsule_simulation::camera::{CameraRig, FollowCamera, SeenSubject};
pub use orbit_camera::{OrbitCamera, OrbitOrder};
pub use path_camera::PathCamera;
pub use path_sight::PathSight;
pub use shot_camera::{ShotCamera, ShownAct, ShownBody, ShownTarget};
