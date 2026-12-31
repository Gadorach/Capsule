//! What moves leaves its last places behind it, and a ribbon goes through them.

mod natural_curve;
mod ribbon;
mod trail_carrier;
mod trail_places;
mod trail_shape;

pub use ribbon::{RIBBON_PARTS, Ribbon};
pub use trail_carrier::TrailCarrier;
pub use trail_places::TrailPlaces;
pub use trail_shape::TrailShape;
