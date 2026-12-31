//! What the tests of the minds start from.

use std::sync::Arc;

use super::scene::Scene;
use crate::arena::test_arena;

/// A stage with two floors, at the heights 0 and 100, and a wall from 100 to 200 that faces the middle.
pub(super) fn two_floors() -> Arc<Scene> {
    Arc::new(Scene {
        arena: Arc::new(test_arena::two_floors()),
        units: Vec::new(),
        marks: Vec::new(),
        projectiles: Vec::new(),
        hits: Vec::new(),
    })
}
