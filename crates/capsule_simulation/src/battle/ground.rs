use crate::arena::Arena;
use crate::unit::{Carrier, UnitId};

/// What a unit moves on in a tick.
pub(super) struct Ground<'a> {
    pub(super) arena: &'a Arena,
    /// What the units can stand on.
    pub(super) carriers: &'a [Carrier],
    /// The unit that moves.
    pub(super) unit: UnitId,
}
