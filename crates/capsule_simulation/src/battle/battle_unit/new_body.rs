use std::sync::Arc;

use crate::unit::UnitProfile;

/// Another borg a unit becomes, with other hit points.
#[derive(Debug, Clone)]
pub(in crate::battle) struct NewBody {
    /// The borg.
    pub(in crate::battle) profile: Arc<UnitProfile>,
    /// Its colour.
    pub(in crate::battle) colour: String,
    /// Its level.
    pub(in crate::battle) level: i32,
    /// Hit points it has left.
    pub(in crate::battle) health: f32,
    /// Hit points it can have.
    pub(in crate::battle) maximum_health: f32,
    /// Role of its first action, when it has one, instead of that of every borg.
    pub(in crate::battle) first: String,
}
