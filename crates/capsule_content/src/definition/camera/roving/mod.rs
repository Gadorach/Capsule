//! How a camera goes from unit to unit by itself.

mod approach_shot;
mod beside_shot;
mod drawn_turn;
mod drift_shot;
mod roving_definition;
mod roving_shot;
mod shot_distance;
mod still_shot;
mod travel_shot;

pub use approach_shot::ApproachShot;
pub use beside_shot::BesideShot;
pub use drawn_turn::DrawnTurn;
pub use drift_shot::DriftShot;
pub use roving_definition::RovingDefinition;
pub use roving_shot::RovingShot;
pub use shot_distance::ShotDistance;
pub use still_shot::StillShot;
pub use travel_shot::TravelShot;
