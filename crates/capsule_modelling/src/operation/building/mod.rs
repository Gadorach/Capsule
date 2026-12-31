//! Operations that add faces.

mod bridge;
mod duplicate;
mod extrude;
mod extrude_kind;
mod fill;
mod inset;

pub use bridge::Bridge;
pub use duplicate::Duplicate;
pub use extrude::Extrude;
pub use extrude_kind::ExtrudeKind;
pub use fill::Fill;
pub use inset::Inset;
