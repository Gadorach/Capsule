//! What stands on the stages and can be broken.

mod debris_piece;
mod debris_rules;
mod obstacle_definition;
mod obstacle_return;
mod obstacle_rules;
mod obstacle_turns;
mod placed_obstacle;

pub use debris_piece::DebrisPiece;
pub use debris_rules::DebrisRules;
pub use obstacle_definition::ObstacleDefinition;
pub use obstacle_return::ObstacleReturn;
pub use obstacle_rules::ObstacleRules;
pub use obstacle_turns::ObstacleTurns;
pub use placed_obstacle::PlacedObstacle;
