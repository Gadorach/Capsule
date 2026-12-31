//! Operations on what a surface shows and on the joints that carry it.

mod assign_weight;
mod move_image;
mod project_image;
mod projection_kind;
mod smooth_weights;

pub use assign_weight::AssignWeight;
pub use move_image::MoveImage;
pub use project_image::ProjectImage;
pub use projection_kind::ProjectionKind;
pub use smooth_weights::SmoothWeights;
