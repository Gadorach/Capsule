use super::{Squad, StartPlace, UnitSpawn, UnitTally};

/// A place in a battle, which borgs take one after the other.
#[derive(Debug)]
pub(in crate::battle) struct UnitSlot {
    /// What it belongs to.
    pub(in crate::battle) owner: SlotOwner,
    /// Its rank among the units of its team, from a first one that luck chooses.
    pub(in crate::battle) rank: usize,
    /// Ticks before the next borg, once this one has left.
    pub(in crate::battle) return_ticks: Option<u32>,
    /// The borg that has left for another one while it was still well, until that one comes.
    pub(in crate::battle) replaced: Option<ReplacedUnit>,
    /// Whether its voice is not heard for now.
    pub(in crate::battle) is_silent: bool,
    /// Whether losing it counts among the marked units of its team.
    pub(in crate::battle) is_marked: bool,
    /// What its borgs have done.
    pub(in crate::battle) tally: UnitTally,
}

/// A unit that has given its place to another borg of its squad.
#[derive(Debug, Clone, Copy)]
pub(in crate::battle) struct ReplacedUnit {
    /// Where it was.
    pub(in crate::battle) place: StartPlace,
    /// Hit points it had left.
    pub(in crate::battle) health: f32,
    /// How tall it was.
    pub(in crate::battle) height: f32,
}

/// A borg that takes a place.
#[derive(Debug)]
pub(in crate::battle) struct NextBorg {
    /// The borg.
    pub(in crate::battle) spawn: UnitSpawn,
    /// Hit points it had left when it fought, or nothing for all of its own.
    pub(in crate::battle) health: Option<f32>,
}

/// What a slot belongs to.
#[derive(Debug)]
pub(in crate::battle) enum SlotOwner {
    /// Someone and their borgs.
    Squad(Squad),
    /// A unit that comes during the battle, after which the slot is free.
    Wave {
        /// Whether it counts among the special units.
        is_special: bool,
    },
}

impl UnitSlot {
    /// The slot of a squad.
    pub(in crate::battle) const fn squad(squad: Squad) -> Self {
        Self::of(SlotOwner::Squad(squad))
    }

    /// The slot of a unit that comes during the battle.
    pub(in crate::battle) const fn wave(is_special: bool, is_marked: bool) -> Self {
        let mut slot = Self::of(SlotOwner::Wave { is_special });
        slot.is_marked = is_marked;
        slot
    }

    const fn of(owner: SlotOwner) -> Self {
        Self {
            owner,
            rank: 0,
            return_ticks: None,
            replaced: None,
            is_silent: false,
            is_marked: false,
            tally: UnitTally::NOTHING,
        }
    }

    /// The squad it belongs to, if any.
    pub(in crate::battle) const fn squad_of(&self) -> Option<&Squad> {
        match &self.owner {
            SlotOwner::Squad(squad) => Some(squad),
            SlotOwner::Wave { .. } => None,
        }
    }

    /// The squad it belongs to, if any.
    pub(in crate::battle) const fn squad_mut(&mut self) -> Option<&mut Squad> {
        match &mut self.owner {
            SlotOwner::Squad(squad) => Some(squad),
            SlotOwner::Wave { .. } => None,
        }
    }

    /// The borg that takes the place of the one that has left, which was defeated unless it is `replaced`.
    pub(in crate::battle) fn next_borg(&mut self, replaced: Option<&ReplacedUnit>) -> Option<NextBorg> {
        let squad = self.squad_mut()?;
        let spawn = match replaced {
            Some(replaced) => squad.exchange(replaced.health),
            None => squad.advance(),
        };
        let spawn = spawn?.clone();
        Some(NextBorg {
            spawn,
            health: squad.order().health(),
        })
    }

    /// Whether a borg will take the slot without anything else happening.
    pub(in crate::battle) fn is_taken(&self) -> bool {
        let has_next = match &self.owner {
            SlotOwner::Squad(squad) => squad.has_next(),
            SlotOwner::Wave { .. } => false,
        };
        has_next || self.return_ticks.is_some()
    }

    /// Whether another unit can take the slot once its unit has left.
    ///
    /// The slot of a squad stays the one of its leader after the last borg.
    pub(in crate::battle) const fn is_free(&self) -> bool {
        matches!(self.owner, SlotOwner::Wave { .. }) && self.return_ticks.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_slot_of_a_squad_stays_the_same() {
        let squad = UnitSlot::squad(Squad::new(Vec::new(), false));
        assert!(!squad.is_free() && !squad.is_taken());
        assert!(UnitSlot::wave(false, false).is_free());
    }

    #[test]
    fn a_slot_whose_borg_comes_again_is_not_free() {
        let mut slot = UnitSlot::wave(false, false);
        slot.return_ticks = Some(1);
        assert!(!slot.is_free());
    }
}
