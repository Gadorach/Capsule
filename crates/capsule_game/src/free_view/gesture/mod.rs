//! What the mouse and the keys do to a move, a turn or a change of size, and how it is shown.

mod gesture_axes;
mod gesture_input;
mod gesture_values;
mod work_view;

pub use gesture_axes::gesture_axes;
pub use gesture_input::GestureInput;
pub use gesture_values::{gesture_number, gesture_values};
pub use work_view::{WorkView, gesture_step};
