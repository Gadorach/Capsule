//! Operations that change where faces look and how they are lit.

mod flip;
mod recalculate;
mod shade;

pub use flip::Flip;
pub use recalculate::Recalculate;
pub use shade::Shade;
