use std::fmt;
use std::ops::AddAssign;

use super::{BattleRecord, BattleTally};

/// How a mission has ended each time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MissionRecord {
    /// Battles that have ended by themselves.
    pub fought: BattleTally,
    /// Battles that were cut short, by what the campaign was told of them.
    pub cut: BattleTally,
    /// Ticks of its battles, all together.
    pub ticks: u64,
    /// Ticks of the longest battle that was cut short.
    pub cut_ticks: u32,
    /// Most ticks between the last blow of a battle and the moment it was cut short.
    pub quiet_ticks: u32,
}

impl MissionRecord {
    /// Every battle, cut short or not.
    pub(super) const fn battle_count(self) -> u32 {
        self.fought.count() + self.cut.count()
    }
}

impl From<BattleRecord> for MissionRecord {
    fn from(battle: BattleRecord) -> Self {
        let tally = BattleTally::of(battle.is_won);
        let ticks = battle.ticks.into();
        if battle.is_cut {
            Self {
                cut: tally,
                ticks,
                cut_ticks: battle.ticks,
                quiet_ticks: battle.quiet_ticks,
                ..Self::default()
            }
        } else {
            Self {
                fought: tally,
                ticks,
                ..Self::default()
            }
        }
    }
}

impl AddAssign for MissionRecord {
    fn add_assign(&mut self, other: Self) {
        self.fought += other.fought;
        self.cut += other.cut;
        self.ticks += other.ticks;
        self.cut_ticks = self.cut_ticks.max(other.cut_ticks);
        self.quiet_ticks = self.quiet_ticks.max(other.quiet_ticks);
    }
}

impl fmt::Display for MissionRecord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            fought,
            cut,
            ticks,
            cut_ticks,
            quiet_ticks,
        } = self;
        write!(formatter, "{} won, {} lost", fought.wins, fought.losses)?;
        if cut.count() > 0 {
            write!(
                formatter,
                ", {} CUT SHORT within {cut_ticks} ticks ({} told as won, {} as lost, no blow for {quiet_ticks} ticks)",
                cut.count(),
                cut.wins,
                cut.losses
            )?;
        }
        write!(formatter, ", {ticks} ticks")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_battle_that_is_cut_short_is_neither_won_nor_lost() {
        let mut record = MissionRecord::default();
        for (is_won, is_cut, ticks) in [(true, true, 900), (true, false, 500), (false, false, 400)] {
            record += BattleRecord {
                is_won,
                is_cut,
                ticks,
                quiet_ticks: ticks / 10,
            }
            .into();
        }
        assert_eq!(record.fought, BattleTally { wins: 1, losses: 1 });
        assert_eq!(record.cut, BattleTally { wins: 1, losses: 0 });
        assert_eq!((record.battle_count(), record.ticks), (3, 1800));
        assert_eq!((record.cut_ticks, record.quiet_ticks), (900, 90));
        let told = record.to_string();
        assert!(told.starts_with("1 won, 1 lost, 1 CUT SHORT"), "{told}");
    }
}
