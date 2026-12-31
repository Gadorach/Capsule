use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::combat::AmmunitionDefinition;
use crate::definition::common::DefinitionId;

/// What the borgs have at the levels that no battle gives them, below the first one or over the last one.
///
/// The disc keeps what every borg has at each level in one list, where these levels find what is there for other borgs,
/// or what comes before and after the list.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrayLevels {
    /// Where the lists have the first level of each borg.
    pub borgs: BTreeMap<DefinitionId, StrayPlace>,
    /// Steps from that place to the first level of each colour.
    pub colours: BTreeMap<String, usize>,
    /// Hit points.
    pub health: Vec<i32>,
    /// Each ammunition.
    pub ammunition: BTreeMap<String, Vec<AmmunitionDefinition>>,
    /// Experience with which a borg reaches the next level, the colour changing nothing.
    pub experience: Vec<i32>,
}

/// Where the first level of a borg is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrayPlace {
    /// Among the hit points and the ammunition.
    pub record: usize,
    /// Among the experience.
    pub experience: usize,
}

impl StrayLevels {
    /// Hit points of a borg in a colour and at a level, from 0, or nothing when the lists do not have them.
    #[must_use]
    pub fn health(&self, borg: &DefinitionId, colour: &str, level: i32) -> Option<i32> {
        self.health.get(self.record(borg, colour, level)?).copied()
    }

    /// Its ammunition, by name.
    #[must_use]
    pub fn ammunition(
        &self,
        borg: &DefinitionId,
        colour: &str,
        level: i32,
    ) -> Option<BTreeMap<String, AmmunitionDefinition>> {
        let record = self.record(borg, colour, level)?;
        let ammunition = self.ammunition.iter();
        ammunition
            .map(|(name, records)| Some((name.clone(), *records.get(record)?)))
            .collect()
    }

    fn record(&self, borg: &DefinitionId, colour: &str, level: i32) -> Option<usize> {
        let first = self.borgs.get(borg)?.record + self.colours.get(colour)?;
        first.checked_add_signed(level.try_into().ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definition::borg::combat::Reload;

    #[test]
    fn a_level_no_battle_gives_finds_what_is_around_those_of_the_borg() {
        let borg: DefinitionId = "second".parse().expect("a valid name");
        let supply = |maximum| AmmunitionDefinition {
            initial: maximum,
            maximum,
            reload: Reload::Never,
            reload_ticks: 0,
        };
        let place = StrayPlace {
            record: 2,
            experience: 0,
        };
        let levels = StrayLevels {
            borgs: BTreeMap::from([(borg.clone(), place)]),
            colours: BTreeMap::from([("normal".to_owned(), 0), ("gold".to_owned(), 1)]),
            health: vec![100, 110, 200, 210, -5],
            ammunition: BTreeMap::from([("shot".to_owned(), (1..5).map(supply).collect())]),
            experience: Vec::new(),
        };
        let health = |colour, level| levels.health(&borg, colour, level);
        assert_eq!(
            [-3, -2, -1, 2].map(|level| health("normal", level)),
            [None, Some(100), Some(110), Some(-5)]
        );
        assert_eq!(health("gold", -1), Some(200));
        assert_eq!(health("silver", 0), None);
        assert_eq!(
            levels.health(&"first".parse().expect("a valid name"), "gold", 0),
            None
        );

        let shots = |level| Some(levels.ammunition(&borg, "normal", level)?["shot"].maximum);
        assert_eq!([-1, 1, 2].map(shots), [Some(2), Some(4), None]);
    }
}
