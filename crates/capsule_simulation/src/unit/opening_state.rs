use capsule_content::definition::borg::combat::OpeningDefinition;

use super::GunTurn;

/// How far a part of a body that lets things in or out is open.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpeningState {
    definition: OpeningDefinition,
    /// Ticks of its way it has made.
    ticks: u32,
    /// Ticks it still has to stay open.
    held: u32,
}

impl OpeningState {
    /// A closed one.
    pub(crate) const fn new(definition: OpeningDefinition) -> Self {
        Self {
            definition,
            ticks: 0,
            held: 0,
        }
    }

    /// Slot of the joint that turns.
    pub(crate) const fn joint(&self) -> usize {
        self.definition.joint
    }

    /// Makes it open, or stay open.
    pub(crate) const fn open(&mut self) {
        self.held = self.definition.held_ticks;
    }

    /// Lets a tick pass.
    pub(crate) const fn pass(&mut self) {
        if self.held == 0 {
            self.ticks = self.ticks.saturating_sub(1);
        } else if self.ticks < self.definition.ticks {
            self.ticks += 1;
        } else {
            self.held -= 1;
        }
    }

    /// The share of its way it has made, from 0 to 1.
    pub(crate) fn share(&self) -> f32 {
        self.ticks as f32 / self.definition.ticks.max(1) as f32
    }

    /// The turn of its joint.
    pub(crate) fn turn(&self) -> GunTurn {
        GunTurn {
            pitch: self.definition.tilt * self.share(),
            ..GunTurn::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HATCH: OpeningDefinition = OpeningDefinition {
        joint: 3,
        tilt: -20.0,
        ticks: 2,
        held_ticks: 1,
    };

    #[test]
    fn an_opening_opens_waits_and_closes() {
        let mut opening = OpeningState::new(HATCH);
        opening.open();
        let mut tilt = || {
            opening.pass();
            opening.turn().pitch
        };
        let tilts = [(); 6].map(|()| tilt());
        assert_eq!(tilts, [-10.0, -20.0, -20.0, -10.0, 0.0, 0.0]);
    }

    #[test]
    fn an_opening_nobody_asks_for_stays_closed() {
        let mut opening = OpeningState::new(HATCH);
        opening.pass();
        assert_eq!(opening.share(), 0.0);
    }
}
