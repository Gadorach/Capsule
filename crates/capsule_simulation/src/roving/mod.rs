//! A camera that goes from unit to unit by itself.

mod roving_camera;
mod roving_scene;
mod roving_subject;
mod roving_way;

pub use roving_camera::{RovingCamera, RovingLook};
pub use roving_scene::RovingScene;
pub use roving_subject::RovingSubject;
use roving_way::RovingWay;
