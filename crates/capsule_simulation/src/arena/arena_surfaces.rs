use capsule_content::definition::StageBounds;
use capsule_model::collision::{CollisionMesh, CollisionTriangle};
use glam::Vec3;

use super::ArenaMargins;

/// How far a level floor goes on each side of the origin.
const LEVEL_REACH: f32 = 1.0e5;

/// The surfaces an arena is made of.
#[derive(Debug, Clone, PartialEq)]
pub struct ArenaSurfaces {
    /// What units stand on.
    pub floor: CollisionMesh,
    /// What bodies cannot go through.
    pub walls: CollisionMesh,
    /// What limits how high units go.
    pub ceiling: CollisionMesh,
    /// Space units stay in.
    pub bounds: StageBounds,
    /// What the rules say about its limits.
    pub margins: ArenaMargins,
}

impl ArenaSurfaces {
    /// A floor at the height 0, without anything else for further than anything goes.
    #[must_use]
    pub fn level(margins: ArenaMargins) -> Self {
        let half = |side: f32| CollisionTriangle {
            corners: [[-1.0, -1.0], [1.0, 1.0], [side, -side]]
                .map(|[x, z]| Vec3::new(x, 0.0, z) * LEVEL_REACH),
            normal: Vec3::Y,
        };
        Self {
            floor: CollisionMesh::new(vec![half(1.0), half(-1.0)]),
            walls: CollisionMesh::default(),
            ceiling: CollisionMesh::default(),
            bounds: StageBounds {
                minimum: [-LEVEL_REACH; 3],
                maximum: [LEVEL_REACH; 3],
            },
            margins,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::Arena;

    #[test]
    fn a_level_floor_is_everywhere_at_the_same_height() {
        let margins = ArenaMargins {
            units: 0.0,
            shots: 50.0,
            lowest_shot: -200.0,
            hanging_wall: -0.5,
        };
        let arena = Arena::new(ArenaSurfaces::level(margins));
        for [x, z] in [[0.0, 0.0], [700.0, 700.0], [-3000.0, 20.0], [40_000.0, -90_000.0]] {
            let floor = arena.floor_at(x, z, 100.0);
            assert_eq!((floor.height, floor.normal), (0.0, Vec3::Y), "{x} {z}");
        }
    }
}
