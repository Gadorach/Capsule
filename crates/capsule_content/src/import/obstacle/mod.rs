//! What stands on the stages of the disc and can be broken.

mod imported_obstacles;
mod obstacle_bindings;
mod obstacle_importer;
mod obstacle_list;
mod obstacle_table;

pub(super) use imported_obstacles::ImportedObstacles;
pub use obstacle_bindings::ObstacleBindings;
pub(super) use obstacle_importer::ObstacleImporter;
use obstacle_list::{ObstaclePart, read_list};
use obstacle_table::ObstacleTable;
