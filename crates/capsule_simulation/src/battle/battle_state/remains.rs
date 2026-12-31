use super::Battle;
use crate::battle::projectile::Launch;
use crate::battle::{BattleError, Projectile};

/// What the projectiles leave behind.
impl Battle {
    /// Makes what the projectiles have left behind appear when it has waited enough, with what it leaves behind
    /// at once.
    ///
    /// What goes on leaving something after the limit of the rules does so in the next tick.
    pub(super) fn release_remains(&mut self) -> Result<(), BattleError> {
        let units = &self.units;
        for legacy in &mut self.legacies {
            if !units[legacy.owner.0].is_still {
                legacy.wait = legacy.wait.saturating_sub(1);
            }
        }
        for _ in 0..self.rules.definition.transition_limit {
            self.gather_remains(0);
            let remains = self.appearing_remains();
            if remains.is_empty() {
                break;
            }
            let remains = self.start_shots(remains)?;
            self.projectiles.extend(remains);
        }
        Ok(())
    }

    /// Takes what the projectiles have left behind since the last call, which waits for some ticks.
    pub(super) fn gather_remains(&mut self, wait: u32) {
        let projectiles = self.projectiles.iter_mut();
        let left = projectiles.flat_map(|projectile| projectile.take_left(wait));
        self.legacies.extend(left);
    }

    /// Launches what does not wait any more.
    fn appearing_remains(&mut self) -> Vec<Projectile> {
        let ready: Vec<_> = self.legacies.extract_if(.., |legacy| legacy.wait == 0).collect();
        let mut remains = Vec::with_capacity(ready.len());
        for legacy in ready {
            self.shot_count += 1;
            let target = legacy.target.and_then(|target| self.aimable(target));
            let launch = Launch {
                owner: legacy.owner,
                unit: &self.units[legacy.owner.0],
                profile: &legacy.profile,
                team: legacy.team,
                name: legacy.what.name,
                place: Some(legacy.what.place),
                joint: legacy.what.joint,
                size: legacy.what.size,
                delay: 0.0,
                extra: legacy.what.extra,
                target: target.map(|target| {
                    let is_ally = self.units[target.unit.0].state().team == legacy.team;
                    target.seen_from(legacy.origin, is_ally)
                }),
                number: self.shot_count,
            };
            remains.extend(Projectile::new(launch, &self.rules.behaviours));
        }
        remains
    }
}
