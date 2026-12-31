use std::collections::BTreeMap;

use serde::Deserialize;
use toml::Table;

use super::{LayoutReference, ShotRecord};

/// What no table tells, for some records or some places of a layout only.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParticularConstants {
    /// Records it is for, or nothing for all of them.
    #[serde(default)]
    pub records: Vec<u32>,
    /// Places it is for, or nothing for all of them.
    #[serde(default)]
    pub places: Vec<u32>,
    /// What is changed in the constants of the layout.
    #[serde(default)]
    pub constants: Table,
    /// Other projectiles they refer to as well, by the path of the field that names them.
    #[serde(default)]
    pub others: BTreeMap<String, LayoutReference>,
}

impl ParticularConstants {
    /// Whether they are for a shot.
    pub(super) fn concern(&self, shot: ShotRecord) -> bool {
        let has = |numbers: &[u32], number| numbers.is_empty() || numbers.contains(&number);
        has(&self.records, shot.record()) && has(&self.places, shot.place())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_that_is_not_given_changes_nothing() {
        let particular = |records: &[u32], places: &[u32]| ParticularConstants {
            records: records.to_vec(),
            places: places.to_vec(),
            constants: Table::new(),
            others: BTreeMap::new(),
        };
        let shot = ShotRecord::Placed([3, 1]);
        assert!(particular(&[], &[]).concern(shot));
        assert!(particular(&[2, 3], &[]).concern(shot));
        assert!(particular(&[3], &[1]).concern(shot));
        assert!(!particular(&[3], &[0]).concern(shot));
        assert!(!particular(&[2], &[]).concern(shot));
    }
}
