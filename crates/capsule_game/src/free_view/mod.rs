//! What the editors that show things from any side share.

mod camera;
mod floor;
mod gesture;
mod view_colours;
mod view_text;

pub use camera::{FrameRequest, ViewKey, camera_view, follow_key, follow_mouse, show_compass};
pub use floor::floor;
pub use gesture::{GestureInput, WorkView, gesture_axes, gesture_number, gesture_step, gesture_values};
pub use view_colours::{AXIS_COLOURS, BACKGROUND, SELECTED_COLOUR};
pub use view_text::{ViewText, show_view_text};
