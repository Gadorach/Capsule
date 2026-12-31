use std::sync::Arc;

use glam::Vec3;
use rhai::{Array, Dynamic};

use super::{Bystander, Hold, Shove, Surroundings};
use crate::unit::{UnitId, UnitProfile};

/// What a projectile does with the units around it.
#[derive(Debug, Clone, Default)]
pub(in crate::battle::projectile) struct Dealings {
    /// The units, for a behaviour that sees them and only while it runs.
    around: Option<Arc<Surroundings>>,
    /// The unit it has struck since its last movement and the joint that was struck, unless something guarded it.
    struck: Option<(UnitId, Option<usize>)>,
    /// What it holds.
    hold: Option<Hold>,
    /// The pushes it has just given.
    shoves: Vec<Shove>,
}

impl Dealings {
    /// Lets it see the units.
    pub(in crate::battle::projectile) fn look_around(&mut self, around: Arc<Surroundings>) {
        self.around = Some(around);
    }

    /// Lets it see them no more, and takes the pushes it has given.
    pub(in crate::battle::projectile) fn look_away(&mut self) -> Vec<Shove> {
        self.around = None;
        std::mem::take(&mut self.shoves)
    }

    /// Notes that it has struck a unit that nothing guarded, on a joint.
    pub(in crate::battle::projectile) fn note_strike(&mut self, unit: UnitId, joint: Option<usize>) {
        self.struck.get_or_insert((unit, joint));
    }

    /// Forgets the unit it has struck.
    pub(in crate::battle::projectile) const fn forget_strike(&mut self) {
        self.struck = None;
    }

    /// The unit it holds.
    pub(in crate::battle::projectile) fn held_unit(&self) -> Option<UnitId> {
        self.hold.map(|hold| hold.unit)
    }

    /// Holds the unit it has just struck by the joint that was struck, from a place of the world, or lets it go.
    pub(in crate::battle::projectile) fn grip(&mut self, grips: bool, place: Vec3) {
        let struck = self.around.as_ref().zip(self.struck).filter(|_| grips);
        self.hold = struck.map(|(around, struck)| Hold::new(around, struck, place));
    }

    /// Where what it holds takes it.
    pub(in crate::battle::projectile) fn held_place(&self) -> Option<Vec3> {
        let (around, hold) = self.around.as_ref().zip(self.hold.as_ref())?;
        Some(hold.place(around))
    }

    /// Pushes units as a script asks.
    pub(in crate::battle::projectile) fn shove(&mut self, asked: Dynamic) -> Result<(), &'static str> {
        self.shoves.extend(Shove::asked(asked)?);
        Ok(())
    }

    /// A unit as a script sees it, or nothing when it does not see the units.
    pub(in crate::battle::projectile) fn seen(&self, unit: Option<UnitId>) -> Dynamic {
        let seen = self.around.as_ref().zip(unit);
        seen.map_or(Dynamic::UNIT, |(around, unit)| {
            Dynamic::from(Bystander::new(around, unit))
        })
    }

    /// The unit it has just struck, as a script sees it.
    pub(in crate::battle::projectile) fn struck_unit(&self) -> Dynamic {
        self.seen(self.struck.map(|(unit, _)| unit))
    }

    /// The units that have not left and are the same borg as the one with a profile, as a script sees them.
    pub(in crate::battle::projectile) fn kin(&self, profile: &UnitProfile) -> Array {
        let around = self.around.iter();
        let kin = around
            .flat_map(Bystander::all)
            .filter(|unit| unit.profile().base_id() == profile.base_id());
        kin.map(Dynamic::from).collect()
    }

    /// Where a straight line first goes into what stands in the way, as a script sees it.
    pub(in crate::battle::projectile) fn obstacle_between(&self, from: Vec3, to: Vec3) -> Dynamic {
        let around = self.around.as_ref();
        let place = around.and_then(|around| around.obstacle_between(from, to));
        place.map_or(Dynamic::UNIT, Dynamic::from)
    }

    /// Every unit that has not left, as a script sees them.
    pub(in crate::battle::projectile) fn units(&self) -> Array {
        let around = self.around.iter();
        around.flat_map(Bystander::all).map(Dynamic::from).collect()
    }
}
