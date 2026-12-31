//! From the surfaces of a model to the geometry being edited, and back to what has changed in them.

mod opening;
mod surface_changes;
mod weld_reach;
mod welding;

pub use opening::OpenedSurface;
pub use surface_changes::surface_changes;
pub(crate) use weld_reach::WeldReach;
