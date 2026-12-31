use std::collections::BTreeMap;

use crate::definition::common::DefinitionId;
use crate::definition::obstacle::{ObstacleDefinition, PlacedObstacle};

/// Everything that can be broken on the disc.
#[derive(Debug, Default)]
pub(in crate::import) struct ImportedObstacles {
    /// Each kind of obstacle.
    pub(in crate::import) definitions: BTreeMap<DefinitionId, ObstacleDefinition>,
    /// The lists of each stage that has some, by its number.
    pub(in crate::import) by_stage: BTreeMap<u32, Vec<Vec<PlacedObstacle>>>,
}
