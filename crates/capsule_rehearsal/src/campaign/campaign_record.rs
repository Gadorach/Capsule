use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use rhai::INT;

use super::{BattleRecord, BattleTally, MissionRecord};

/// What has happened in the campaigns that were played.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CampaignRecord {
    /// Campaigns that have reached their end.
    pub endings: u32,
    /// Ticks from the title to the end, battles included.
    pub ticks: u64,
    /// The missions, by identifier.
    pub missions: BTreeMap<String, MissionRecord>,
    /// Battles with each partner who was chosen, by number, 0 being nobody.
    pub partners: BTreeMap<INT, u32>,
    /// The scenes of the map that were played.
    pub events: BTreeSet<String>,
    /// How many rewards of each kind were shown.
    pub rewards: BTreeMap<String, u32>,
    /// The screens that were opened.
    pub screens: BTreeSet<String>,
}

impl CampaignRecord {
    /// Keeps the end of a battle.
    pub(super) fn finish(&mut self, mission: &str, battle: BattleRecord) {
        *self.missions.entry(mission.to_owned()).or_default() += battle.into();
    }

    /// Battles of every mission.
    pub(super) fn battle_count(&self) -> u32 {
        let missions = self.missions.values();
        missions.map(|record| record.battle_count()).sum()
    }

    /// Battles of a mission.
    pub(super) fn battles(&self, mission: &str) -> u32 {
        let record = self.missions.get(mission);
        record.map_or(0, |record| record.battle_count())
    }

    /// The battles that have ended by themselves, and those that were cut short.
    fn tallies(&self) -> (BattleTally, BattleTally) {
        let mut tallies = (BattleTally::default(), BattleTally::default());
        for record in self.missions.values() {
            tallies.0 += record.fought;
            tallies.1 += record.cut;
        }
        tallies
    }
}

impl fmt::Display for CampaignRecord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            formatter,
            "campaigns finished: {}, in {} ticks",
            self.endings, self.ticks
        )?;
        let (fought, cut) = self.tallies();
        writeln!(
            formatter,
            "battles: {} won, {} lost, {} CUT SHORT",
            fought.wins,
            fought.losses,
            cut.count()
        )?;
        for (mission, record) in &self.missions {
            writeln!(formatter, "{mission}: {record}")?;
        }
        writeln!(formatter, "partners: {:?}", self.partners)?;
        writeln!(formatter, "scenes: {:?}", self.events)?;
        writeln!(formatter, "rewards: {:?}", self.rewards)?;
        write!(formatter, "screens: {:?}", self.screens)
    }
}
