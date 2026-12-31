use capsule_content::definition::ShotChangeDefinition;
use capsule_content::definition::borg::combat::ShotChange;

/// What the fields a projectile has gone through make of it, little by little.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Alteration {
    speed: Option<Ramp>,
    size: Option<Ramp>,
    /// Size the last field that changes it brings it to.
    last_size: Option<f32>,
}

/// The way of a value to another one.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ramp {
    goal: f32,
    step: f32,
}

impl Alteration {
    /// Starts to change a projectile that has a speed, `size` being the usual one of what its unit shoots.
    pub(super) fn begin(&mut self, change: ShotChange, rule: &ShotChangeDefinition, speed: f32, size: f32) {
        let ramp = |goal| Ramp {
            goal,
            step: rule.step,
        };
        let size = self.last_size.unwrap_or(size) * rule.share;
        match change {
            ShotChange::Faster | ShotChange::Slower => self.speed = Some(ramp(speed * rule.share)),
            ShotChange::Larger => self.resize(ramp(size.min(rule.limit.unwrap_or(f32::MAX)))),
            ShotChange::Smaller => self.resize(ramp(size.max(rule.limit.unwrap_or_default()))),
        }
    }

    const fn resize(&mut self, ramp: Ramp) {
        self.size = Some(ramp);
        self.last_size = Some(ramp.goal);
    }

    /// The speed after this tick and what this tick multiplies it by, as long as it changes.
    pub(super) fn next_speed(&mut self, speed: f32) -> Option<(f32, f32)> {
        let Ramp { goal, step } = self.speed?;
        let next = speed * step;
        let is_there = if step > 1.0 { next >= goal } else { next <= goal };
        if is_there {
            self.speed = None;
        }
        Some((if is_there { goal } else { next }, step))
    }

    /// The size after this tick, as long as it changes.
    pub(super) fn next_size(&mut self, size: f32) -> Option<f32> {
        let Ramp { goal, step } = self.size?;
        let next = size + (goal - size).clamp(-step, step);
        if next == goal {
            self.size = None;
        }
        Some(next)
    }

    /// Whether a field has changed the size, and the strength with it.
    pub(super) const fn has_resized(&self) -> bool {
        self.last_size.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FASTER: ShotChangeDefinition = ShotChangeDefinition {
        share: 4.0,
        step: 2.0,
        limit: None,
        effect: None,
    };
    const LARGER: ShotChangeDefinition = ShotChangeDefinition {
        share: 2.0,
        step: 0.5,
        limit: Some(3.0),
        effect: None,
    };

    #[test]
    fn a_speed_changes_until_it_reaches_its_goal() {
        let mut alteration = Alteration::default();
        assert_eq!(alteration.next_speed(30.0), None);
        alteration.begin(ShotChange::Faster, &FASTER, 30.0, 1.0);
        assert_eq!(alteration.next_speed(30.0), Some((60.0, 2.0)));
        assert_eq!(alteration.next_speed(60.0), Some((120.0, 2.0)));
        assert_eq!(alteration.next_speed(120.0), None);
        assert!(!alteration.has_resized());
    }

    #[test]
    fn each_field_starts_from_the_size_the_last_one_gives() {
        let mut alteration = Alteration::default();
        alteration.begin(ShotChange::Larger, &LARGER, 30.0, 1.0);
        assert!(alteration.has_resized());
        assert_eq!(alteration.next_size(1.0), Some(1.5));
        alteration.begin(ShotChange::Larger, &LARGER, 30.0, 1.0);
        assert_eq!(alteration.next_size(2.6), Some(3.0));
        assert_eq!(alteration.next_size(3.0), None);
    }
}
