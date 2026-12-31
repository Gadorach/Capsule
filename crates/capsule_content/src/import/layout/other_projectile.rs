use crate::import::binding::ProjectileTable;

/// A projectile that another one refers to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherProjectile {
    /// Where it is described.
    pub table: ProjectileTable,
    /// Its record.
    pub record: u32,
}

impl OtherProjectile {
    /// Its name in the borgs.
    #[must_use]
    pub fn name(&self) -> String {
        format!("{}_{}", self.table, self.record)
    }
}
