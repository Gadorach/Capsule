use capsule_content::definition::borg::combat::ShotChange;
use glam::Vec3;

use super::StruckPart;
use crate::unit::{HitReport, Struck, UnitId};

/// Position of something that strikes, in the battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::battle) enum StrikeSource {
    /// A swing of a unit: the position of the unit, and the one of its layer.
    Swing {
        /// The unit.
        unit: usize,
        /// The layer that swings.
        layer: usize,
    },
    /// A projectile.
    Projectile(usize),
}

/// A hit that has just been found.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::battle) struct FoundHit {
    /// What strikes.
    pub(in crate::battle) source: StrikeSource,
    /// What it strikes.
    pub(in crate::battle) struck: Struck,
    /// Part of this that is struck.
    pub(in crate::battle) spot: StruckPart,
    /// Where to show and hear the hit after applying the gameplay response.
    pub(in crate::battle) impact: Vec3,
    /// What the size of this is multiplied by.
    pub(in crate::battle) size: f32,
    /// What going through this changes in what strikes, which goes on as if it had struck nothing.
    pub(in crate::battle) alters: Vec<ShotChange>,
    /// Whether what is struck shows and tells nothing of it, like a shot that makes no spark itself.
    pub(in crate::battle) is_unmarked: bool,
    /// The unit it cannot strike any more, if this covers it.
    pub(in crate::battle) covered: Option<UnitId>,
    /// What brings back what strikes to the place it touches this at, when it goes no farther.
    pub(in crate::battle) recoil: Vec3,
    /// The hit, on the unit that is struck or that what is struck belongs to, if there is one.
    pub(in crate::battle) report: HitReport,
}

impl FoundHit {
    /// The spark it makes, as a line of those of the rules, if it is one that is seen and heard.
    pub(in crate::battle) fn spark(&self) -> Option<usize> {
        let is_marked = self.alters.is_empty() && !self.is_unmarked;
        self.report.strike.spark.filter(|_| is_marked)
    }
}
