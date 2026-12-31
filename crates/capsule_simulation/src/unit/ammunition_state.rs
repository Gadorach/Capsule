use capsule_content::definition::borg::combat::{AmmunitionDefinition, Reload};

/// What a unit can still shoot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AmmunitionState {
    /// What it is, for the level and the colour of the unit.
    pub definition: AmmunitionDefinition,
    /// Shots left.
    pub count: u32,
    /// Ticks since the current reload started.
    pub reload_ticks: f32,
}

impl AmmunitionState {
    /// What a unit starts with.
    pub(crate) const fn new(definition: AmmunitionDefinition) -> Self {
        Self {
            definition,
            count: definition.initial,
            reload_ticks: 0.0,
        }
    }

    /// Reloads for one tick.
    pub(crate) fn advance(&mut self, ticks: f32) {
        let definition = self.definition;
        let reloads = match definition.reload {
            Reload::WhenEmpty => self.count == 0,
            Reload::OneByOne => self.count < definition.maximum,
            Reload::Never => false,
        };
        if !reloads {
            self.reload_ticks = 0.0;
            return;
        }
        self.reload_ticks += ticks;
        let needed = definition.reload_ticks as f32;
        // A shot only comes back once the time of the ones that wait behind it has begun.
        if definition.reload == Reload::OneByOne && self.count + 1 < definition.maximum {
            if self.reload_ticks > needed {
                self.reload_ticks -= needed;
                self.count += 1;
            }
        } else if self.reload_ticks >= needed {
            self.reload_ticks = 0.0;
            self.count = definition.maximum;
        }
    }

    /// Gives a shot back, if there is room for it.
    pub(crate) fn give_back(&mut self) {
        self.count = self.definition.maximum.min(self.count + 1);
    }

    /// Takes a shot, if there is one left.
    pub(crate) const fn take(&mut self) -> bool {
        let has_shot = self.count > 0;
        self.count = self.count.saturating_sub(1);
        has_shot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(reload: Reload, count: u32, ticks: u32) -> u32 {
        let definition = AmmunitionDefinition {
            initial: count,
            maximum: 3,
            reload,
            reload_ticks: 10,
        };
        let mut state = AmmunitionState::new(definition);
        (0..ticks).for_each(|_| state.advance(1.0));
        state.count
    }

    #[test]
    fn everything_comes_back_only_once_empty() {
        assert_eq!(after(Reload::WhenEmpty, 1, 50), 1);
        assert_eq!(
            (after(Reload::WhenEmpty, 0, 9), after(Reload::WhenEmpty, 0, 10)),
            (0, 3)
        );
    }

    #[test]
    fn shots_come_back_one_by_one() {
        assert_eq!(
            [10, 11, 19, 20].map(|ticks| after(Reload::OneByOne, 1, ticks)),
            [1, 2, 2, 3]
        );
        assert_eq!(after(Reload::Never, 0, 50), 0);
    }

    #[test]
    fn nothing_is_taken_from_nothing() {
        let mut state = AmmunitionState::new(AmmunitionDefinition {
            initial: 1,
            maximum: 1,
            reload: Reload::Never,
            reload_ticks: 0,
        });
        assert!(state.take() && !state.take());
        state.give_back();
        state.give_back();
        assert!(state.take() && !state.take());
    }
}
