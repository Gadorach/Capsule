//! What is between two close moments of something that moves.

mod stride;
mod transform;
mod view_stride;

pub use stride::Stride;
pub use transform::transform_between;
pub use view_stride::ViewStride;
