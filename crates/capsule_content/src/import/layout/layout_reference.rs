use serde::Deserialize;

use super::OtherProjectile;
use crate::import::binding::ProjectileTable;

/// A projectile that all the ones of a layout refer to.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutReference {
    /// Layout that describes it, or table the program knows.
    pub layout: ProjectileTable,
    /// Its record, or nothing for the one of the projectile that refers to it.
    #[serde(default)]
    pub record: Option<u32>,
}

impl LayoutReference {
    /// The projectile that the one with a record refers to.
    pub(super) fn of(&self, record: u32) -> OtherProjectile {
        OtherProjectile {
            table: self.layout.clone(),
            record: self.record.unwrap_or(record),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reference_without_a_record_follows_the_one_of_its_projectile() {
        let reference = |record| LayoutReference {
            layout: ProjectileTable::Layout("flame".to_owned()),
            record,
        };
        assert_eq!(reference(None).of(2).name(), "flame_2");
        assert_eq!(reference(Some(0)).of(2).name(), "flame_0");
    }
}
