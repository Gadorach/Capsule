//! The view of the model, and what the mouse and the keys do in it.

mod geometry_shapes;
mod gesture_shapes;
mod model_scene;
mod overlay_colours;
mod overlay_shapes;
mod shading;
mod view_status;
#[expect(clippy::module_inception, reason = "the type the module is about")]
mod viewport;
mod viewport_options;

pub use shading::Shading;
pub use viewport::Viewport;
pub use viewport_options::ViewportOptions;
