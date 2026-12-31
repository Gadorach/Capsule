//! The camera of an editor, and what the mouse and the keys do to it.

mod axis_compass;
mod camera_controls;
mod camera_view;
mod view_key;

pub use axis_compass::show_compass;
pub use camera_controls::{FrameRequest, follow_key, follow_mouse};
pub use camera_view::camera_view;
pub use view_key::ViewKey;
