use super::{Battle, Match};

/// Run arrivals, idle poses, camera and speech on the simulation clock.
/// As in battle_lead.rhai, the battle starts accepting commands only on Fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening {
    Arriving { objective: bool },
    Objective(u32),
    Ready(u32),
    Playing(u64),
}

impl Default for Opening {
    fn default() -> Self {
        Self::Playing(0)
    }
}

impl Match {
    pub fn begin_opening(&mut self, objective: bool) {
        self.battle.set_played(false);
        self.opening = Opening::Arriving { objective };
    }
}

impl Opening {
    pub(super) fn release(&mut self, battle: &mut Battle, tick: u64) {
        if *self == Self::Ready(90) {
            *self = Self::Playing(tick);
            battle.set_played(true);
        }
    }

    pub fn playing(self) -> bool {
        matches!(self, Self::Playing(_))
    }

    pub(super) fn advance(&mut self, battle: &Battle) {
        *self = match *self {
            Self::Arriving { .. } if battle.expects_units() => return,
            Self::Arriving { objective: true } => Self::Objective(1),
            Self::Objective(t) if t < 120 => Self::Objective(t + 1),
            Self::Objective(_) | Self::Arriving { .. } => Self::Ready(1),
            Self::Ready(t) => Self::Ready(t + 1),
            Self::Playing(_) => return,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    use capsule_simulation::input::UnitCommand;
    use std::path::Path;

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn arrivals_and_ready_hold_both_sides_and_the_clock() -> anyhow::Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").unwrap();
        let cache = std::env::var_os("CAPSULE_CACHE").unwrap();
        let game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        for objective in [false, true] {
            let mut plan = game.setup(game.defaults(), 42)?;
            plan.ending.time = Some(3600);
            let mut scene = game.deploy(plan, 42, true)?;
            scene.begin_opening(objective);
            let mut ready = 0;
            let mut goal = 0;
            let command = UnitCommand {
                attack: true,
                special: true,
                jump: true,
                ..Default::default()
            };
            for _ in 0..600 {
                scene.tick(command)?;
                match scene.opening {
                    Opening::Arriving { .. } => assert!(scene.battle.expects_units()),
                    Opening::Objective(_) => goal += 1,
                    Opening::Ready(_) => ready += 1,
                    Opening::Playing(start) => {
                        assert_eq!(scene.timing.ticks, start + 1);
                        break;
                    }
                }
                assert_eq!(scene.battle.clock().unwrap().ticks, 3600);
                assert!(scene.battle.projectiles().is_empty());
                assert!(
                    scene
                        .battle
                        .units()
                        .all(|(_, u)| !u.state().body.action.starts_with("planned_"))
                );
            }
            assert!(scene.opening.playing());
            assert_eq!(scene.battle.clock().unwrap().ticks, 3599);
            assert_eq!(ready, 90);
            assert_eq!(goal, if objective { 120 } else { 0 });
        }
        Ok(())
    }
}
