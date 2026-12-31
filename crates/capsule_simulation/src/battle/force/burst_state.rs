use capsule_content::definition::BurstDefinition;

/// What a team has gathered to burst.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BurstState {
    /// What it has gathered; it goes away during the burst.
    pub gathered: f32,
    /// What it must gather.
    pub full: f32,
    /// What it has gathered since the battle has begun, less what it has lost.
    pub total: f32,
    /// Ticks left to the burst, while it lasts.
    pub ticks: u32,
    /// Ticks the burst lasts.
    length: u32,
}

impl BurstState {
    /// Nothing gathered yet.
    pub(in crate::battle) const fn new(definition: &BurstDefinition) -> Self {
        Self {
            gathered: 0.0,
            full: definition.full,
            total: 0.0,
            ticks: 0,
            length: 0,
        }
    }

    /// Whether the units of the team burst.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        self.ticks > 0
    }

    /// Whether the team can start its burst.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        !self.is_active() && self.full > 0.0 && self.gathered >= self.full
    }

    /// Adds what the hits of a tick give, or takes it.
    pub(in crate::battle) fn gather(&mut self, amount: f32) {
        if !self.is_active() {
            if self.gathered + amount >= 0.0 {
                self.total += amount;
            }
            self.gathered = (self.gathered + amount).clamp(0.0, self.full);
        }
    }

    /// Starts a burst that lasts some ticks.
    pub(in crate::battle) const fn start(&mut self, ticks: u32) {
        self.ticks = ticks;
        self.length = ticks;
    }

    /// Lets a tick of the burst pass, and tells whether it has just ended.
    pub(in crate::battle) fn advance(&mut self) -> bool {
        if !self.is_active() {
            return false;
        }
        self.ticks -= 1;
        self.gathered = (self.full * self.ticks as f32 / self.length as f32).floor();
        !self.is_active()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_full_team_can_burst_until_it_is_empty() {
        let mut burst = BurstState::new(&BurstDefinition {
            full: 300.0,
            ticks: 6,
            callers: 2,
            show: Vec::new(),
            commander_gains: BTreeMap::new(),
        });
        burst.gather(200.0);
        assert!(!burst.is_ready());
        burst.gather(200.0);
        assert!(burst.is_ready() && burst.gathered == 300.0 && burst.total == 400.0);
        burst.start(6);
        assert!(!burst.advance());
        assert_eq!(burst.gathered, 250.0);
        burst.gather(100.0);
        assert_eq!(burst.gathered, 250.0);
        let ends: Vec<bool> = (0..6).map(|_| burst.advance()).collect();
        assert_eq!(ends, [false, false, false, false, true, false]);
        assert_eq!((burst.gathered, burst.is_active()), (0.0, false));
    }
}
