use std::collections::BTreeMap;

use capsule_content::definition::borg::combat::AmmunitionDefinition;
use capsule_content::definition::borg::{LevelGrowth, StrayLevels};

use super::UnitSpawn;

/// What the borgs have at the levels that are not theirs.
#[derive(Debug, Clone, Default)]
pub(in crate::battle) struct FurtherLevels {
    /// What the disc has there.
    pub(in crate::battle) stray: StrayLevels,
    /// What the levels past the last one add, instead of what the disc has.
    pub(in crate::battle) growth: Option<LevelGrowth>,
}

impl FurtherLevels {
    /// Hit points a borg starts with, or nothing when it has none in its colour.
    pub(in crate::battle) fn health(&self, spawn: &UnitSpawn) -> Option<f32> {
        let borg = &spawn.profile.borg;
        let own = || {
            borg.health_at(&spawn.colour, spawn.level)
                .map(|health| health as f32)
        };
        if let Some(growth) = self.growth {
            return Some((own()? * libm::fmaf(growth.health, self.past(spawn), 1.0)).floor());
        }
        let is_stray = !borg.has_level(&spawn.colour, spawn.level);
        let stray = is_stray.then(|| self.stray.health(&spawn.profile.id, &spawn.colour, spawn.level));
        stray.flatten().map(|health| health as f32).or_else(own)
    }

    /// What a borg can shoot before it has to wait, by name.
    pub(in crate::battle) fn ammunition(&self, spawn: &UnitSpawn) -> BTreeMap<String, AmmunitionDefinition> {
        let borg = &spawn.profile.borg;
        let is_stray = self.growth.is_none() && !borg.has_level(&spawn.colour, spawn.level);
        let stray = is_stray.then(|| {
            self.stray
                .ammunition(&spawn.profile.id, &spawn.colour, spawn.level)
        });
        stray
            .flatten()
            .unwrap_or_else(|| borg.ammunition_at(&spawn.colour, spawn.level).clone())
    }

    /// Share of the damage of its strikes that the levels of a borg add.
    pub(in crate::battle) fn strikes(&self, spawn: &UnitSpawn) -> f32 {
        self.growth
            .map_or(0.0, |growth| growth.strikes * self.past(spawn))
    }

    /// Levels a borg has past the last one of its own.
    fn past(&self, spawn: &UnitSpawn) -> f32 {
        spawn.profile.borg.levels_past(&spawn.colour, spawn.level) as f32
    }
}
