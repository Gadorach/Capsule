use super::{SquadOrder, UnitSpawn};
use crate::input::ReserveStep;

/// The borgs someone leads into battle, one at a time.
#[derive(Debug, Clone)]
pub(in crate::battle) struct Squad {
    borgs: Vec<UnitSpawn>,
    order: SquadOrder,
    /// What goes on in their place once the last one is defeated.
    last_resort: Option<Box<UnitSpawn>>,
}

impl Squad {
    /// A squad whose first borg fights, `repeats` telling whether they all come back once the last one is defeated.
    pub(in crate::battle) fn new(borgs: Vec<UnitSpawn>, repeats: bool) -> Self {
        Self {
            order: SquadOrder::new(borgs.len(), repeats),
            borgs,
            last_resort: None,
        }
    }

    /// The squad whose borgs come with some hit points, those that have nothing having all of theirs.
    pub(in crate::battle) fn with_health(self, health: &[Option<u32>]) -> Self {
        Self {
            order: self.order.with_health(health),
            ..self
        }
    }

    /// The squad with a borg that goes on without end once the last one is defeated.
    pub(in crate::battle) fn with_last_resort(self, last_resort: Option<UnitSpawn>) -> Self {
        Self {
            last_resort: last_resort.map(Box::new),
            ..self
        }
    }

    /// Whether another borg follows the one that fights once it is defeated.
    pub(in crate::battle) fn has_next(&self) -> bool {
        self.order.has_next() || self.last_resort.is_some()
    }

    /// Whether only the last resort can follow the borg that fights.
    pub(in crate::battle) fn awaits_last_resort(&self) -> bool {
        !self.order.has_next() && self.last_resort.is_some()
    }

    /// Which borg fights, and which ones can still come.
    pub(in crate::battle) const fn order(&self) -> &SquadOrder {
        &self.order
    }

    /// The borgs, in order, with the hit points of those that have lost some and do not fight.
    pub(in crate::battle) fn members(&self) -> impl Iterator<Item = (&UnitSpawn, Option<f32>)> {
        self.borgs.iter().zip(self.order.remains())
    }

    /// The borgs that can still fight after this one.
    pub(in crate::battle) fn waiting(&self) -> impl Iterator<Item = &UnitSpawn> {
        self.order.waiting().filter_map(|member| self.borgs.get(member))
    }

    /// Chooses another borg to come next.
    pub(in crate::battle) fn choose(&mut self, step: ReserveStep) {
        self.order.choose(step);
    }

    /// Sends the next borg once the one that fights is defeated, if there is one.
    ///
    /// The last resort has the level of the last borg.
    pub(in crate::battle) fn advance(&mut self) -> Option<&UnitSpawn> {
        if let Some(member) = self.order.advance() {
            return self.borgs.get(member);
        }
        let last = self.borgs.get(self.order.current());
        let last_resort = self.last_resort.as_deref_mut()?;
        if let Some(last) = last {
            last_resort.level = last.level;
        }
        Some(last_resort)
    }

    /// Sends the borg that was chosen in the place of the one that fights, which keeps its hit points.
    pub(in crate::battle) fn exchange(&mut self, health: f32) -> Option<&UnitSpawn> {
        let member = self.order.exchange(health);
        member.and_then(|member| self.borgs.get(member))
    }
}
