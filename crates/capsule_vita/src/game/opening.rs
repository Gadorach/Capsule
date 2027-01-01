use super::{Battle, Match};

/// Run arrivals, idle poses, camera and speech on the simulation clock.
/// As in battle_lead.rhai, the battle starts accepting commands only on Fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening {
    Arriving { objective: bool },
    Scanned,
    Objective(u32),
    Ready(u32),
    CountdownEnded,
    Released,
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
    pub fn playing(self) -> bool {
        matches!(self, Self::Playing(_))
    }

    // GG4E08: 80029164 dispatches one scene handler before the actor pass.
    // 80029218 sees the last ready write on the following visit; even a
    // zero objective timer takes a separate visit through 80029388.
    pub(super) fn before_actors(&mut self, battle: &mut Battle, tick: u64) {
        *self = match *self {
            Self::Arriving { .. } if battle.expects_units() => return,
            Self::Arriving { objective: true } => Self::Objective(1),
            Self::Arriving { objective: false } => Self::Scanned,
            Self::Objective(t) if t < 120 => Self::Objective(t + 1),
            Self::Objective(_) | Self::Scanned => Self::Ready(1),
            Self::Ready(90) => Self::CountdownEnded,
            Self::Ready(t) => Self::Ready(t + 1),
            // 800293DC advances the scene; 80029408 sets status 4 on the
            // next visit. 80054C78 clears the mask without ingesting a pad.
            Self::CountdownEnded => Self::Released,
            Self::Released => {
                battle.set_played(true);
                Self::Playing(tick)
            }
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
    fn time_bomber_pays_for_the_first_live_shot_after_both_arrive() -> anyhow::Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").unwrap();
        let cache = std::env::var_os("CAPSULE_CACHE").unwrap();
        let mut game = Game::load(crate::paths(disc.into(), "../../content"), Path::new(&cache))?;
        let mut plan = game.setup(game.defaults(), 42)?;
        for (team, borg) in plan.teams.iter_mut().zip(["pl000a", "pl0106"]) {
            team.commanders[0].is_player = true;
            team.commanders[0].squad[0].borg = borg.parse()?;
        }
        // GG4E08 dual scene: visit 1 finishes construction (deploy here).
        // Hold the second seat back ten actor visits in the second case.
        let library = std::sync::Arc::get_mut(&mut game.library).unwrap();
        let (id, rules) = library.rules.iter_mut().next().unwrap();
        rules.force.arrivals[2].rest_ticks += 10;
        plan.rules = Some(id.clone());
        let square = UnitCommand {
            attack: true,
            ..Default::default()
        };
        for (arrival, delay) in [(0, 0), (2, 10)] {
            plan.teams[1].commanders[0].start.arrival = arrival;
            let mut scene = game.deploy(plan.clone(), 42, true)?;
            let ids = scene.battle.units().map(|(id, _)| id).collect::<Vec<_>>();
            scene.local_player = Some(ids[1]);
            scene.begin_opening(false);
            let stock = |scene: &Match, seat: usize| {
                scene.battle.unit(ids[seat]).unwrap().state().ammunition["shot"].count
            };
            for visit in 2..=174 + delay {
                scene.tick(if visit == 174 + delay {
                    square
                } else {
                    UnitCommand::default()
                })?;
                assert_eq!((stock(&scene, 0), stock(&scene, 1)), (10, 10));
                assert!(scene.battle.units().all(|(_, u)| !u.input().attack));
                if visit == 81 {
                    assert!(scene.battle.unit(ids[0]).unwrap().state().arrival.is_none());
                    assert_eq!(scene.battle.expects_units(), delay != 0);
                }
                if visit == 82 + delay {
                    assert_eq!(scene.opening, Opening::Scanned);
                }
            }
            assert_eq!(scene.opening, Opening::Released);
            scene.tick(square)?;
            assert!(scene.battle.unit(ids[1]).unwrap().input().attack_pressed);
            assert_eq!((stock(&scene, 0), stock(&scene, 1)), (10, 9));
            assert!(scene.battle.projectiles().iter().any(|p| p.owner == ids[1]));
            scene.tick(square)?;
            assert!(!scene.battle.unit(ids[1]).unwrap().input().attack_pressed);
            assert_eq!(stock(&scene, 1), 9);
        }
        Ok(())
    }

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
            let mut last_arrival = 0;
            let command = UnitCommand {
                attack: true,
                special: true,
                jump: true,
                ..Default::default()
            };
            for _ in 0..600 {
                if scene.battle.expects_units() {
                    last_arrival = scene.timing.ticks + 1;
                }
                scene.tick(command)?;
                match scene.opening {
                    Opening::Arriving { .. } => assert_eq!(last_arrival, scene.timing.ticks),
                    Opening::Scanned => assert_eq!(scene.timing.ticks, last_arrival + 1),
                    Opening::Objective(_) => goal += 1,
                    Opening::Ready(_) => ready += 1,
                    Opening::CountdownEnded => assert_eq!(
                        scene.timing.ticks,
                        last_arrival + if objective { 211 } else { 92 }
                    ),
                    Opening::Released => assert_eq!(
                        scene.timing.ticks,
                        last_arrival + if objective { 212 } else { 93 }
                    ),
                    Opening::Playing(start) => {
                        assert_eq!(scene.timing.ticks, start + 1);
                        assert_eq!(start, last_arrival + if objective { 212 } else { 93 });
                        assert!(
                            scene
                                .battle
                                .unit(scene.player().unwrap())
                                .unwrap()
                                .input()
                                .attack_pressed
                        );
                        break;
                    }
                }
                assert_eq!(scene.battle.clock().unwrap().ticks, 3600);
                assert!(scene.battle.projectiles().is_empty());
                assert!(scene.battle.units().all(|(_, u)| !u.state().is_led
                    && !u.input().attack
                    && !u.state().body.action.starts_with("planned_")));
            }
            assert!(scene.opening.playing());
            assert_eq!(scene.battle.clock().unwrap().ticks, 3599);
            assert_eq!(ready, 90);
            assert_eq!(goal, if objective { 120 } else { 0 });
            scene.tick(command)?;
            assert!(
                !scene
                    .battle
                    .unit(scene.player().unwrap())
                    .unwrap()
                    .input()
                    .attack_pressed
            );
        }
        Ok(())
    }
}
