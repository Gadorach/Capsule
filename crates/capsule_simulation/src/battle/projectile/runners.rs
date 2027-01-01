use crate::luck::Draw;
use capsule_content::definition::borg::combat::RunnerDefinition;
use glam::Vec3;

/// Something that runs along the line a projectile draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Runner {
    /// Distance from the start of its way.
    distance: f32,
    /// That distance a tick ago.
    previous_distance: f32,
    /// Ticks since it left.
    age: u32,
    /// Size along its axes.
    size: Vec3,
}

impl Runner {
    /// How far it is from the start of its way, `share` of a tick after the previous one.
    pub(super) fn distance(&self, share: f32) -> f32 {
        self.previous_distance + (self.distance - self.previous_distance) * share
    }

    /// Ticks since it left, `share` of a tick after the previous one.
    pub(super) fn age(&self, share: f32) -> f32 {
        self.age.saturating_sub(1) as f32 + share
    }

    /// Its size along its axes.
    pub(super) const fn size(&self) -> Vec3 {
        self.size
    }
}

/// Everything that runs along the line a projectile draws.
#[derive(Debug, Clone, Default)]
pub(super) struct Runners {
    /// Ticks since the first one could leave.
    ticks: u32,
    /// How many have left.
    count: u32,
    running: Vec<Runner>,
}

impl Runners {
    /// Those that have not arrived yet.
    pub(super) fn running(&self) -> &[Runner] {
        &self.running
    }

    /// Goes on for one tick along a line of a length, for a unit of a size, and tells whether one that is heard leaves.
    pub(super) fn advance(
        &mut self,
        definition: &RunnerDefinition,
        length: f32,
        scale: f32,
        chance: &mut fastrand::Rng,
    ) -> bool {
        for runner in &mut self.running {
            let step = chance.pick(&definition.steps).copied().unwrap_or(0.0);
            runner.age += 1;
            runner.previous_distance = runner.distance;
            runner.distance += step * definition.size * scale;
        }
        self.running.retain(|runner| runner.distance < length);
        self.ticks += 1;
        if !self.ticks.is_multiple_of(definition.period.max(1)) {
            return false;
        }
        let mut size = || definition.size * (1.0 + definition.swelling * chance.f32());
        self.running.push(Runner {
            distance: 0.0,
            previous_distance: 0.0,
            age: 0,
            size: Vec3::new(size(), size(), size()),
        });
        let is_heard = self.count.is_multiple_of(definition.heard_period.max(1));
        self.count += 1;
        is_heard
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::borg::combat::ProjectilePiece;

    use super::*;

    fn definition() -> RunnerDefinition {
        let piece: ProjectilePiece = toml::from_str("piece = 0").expect("a valid piece");
        RunnerDefinition {
            piece,
            period: 4,
            steps: vec![25.0, 100.0],
            size: 1.0,
            swelling: 0.5,
            goes_back: false,
            waits: false,
            sound: None,
            heard_period: 2,
        }
    }

    #[test]
    fn they_leave_one_after_the_other_and_go_to_the_end_of_the_line() {
        let (definition, mut runners) = (definition(), Runners::default());
        let mut chance = fastrand::Rng::with_seed(1);
        let mut heard = Vec::new();
        for tick in 1..=16 {
            if runners.advance(&definition, 10_000.0, 2.0, &mut chance) {
                heard.push(tick);
            }
        }
        assert_eq!(runners.running().len(), 4);
        assert_eq!(heard, [4, 12]);
        let first = runners.running()[0];
        assert!((600.0..=2400.0).contains(&first.distance(1.0)), "{first:?}");
        assert!(first.distance(0.0) < first.distance(1.0));
        assert!(first.size().min_element() >= 1.0 && first.size().max_element() <= 1.5);
        assert!(!runners.advance(&definition, 10.0, 2.0, &mut chance));
        assert!(runners.running().is_empty());
    }
}
