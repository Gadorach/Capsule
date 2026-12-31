use std::sync::Arc;

use capsule_content::definition::obstacle::{DebrisRules, ObstacleTurns};
use fastrand::Rng;

use super::group_turns::{GroupChange, GroupTurns};
use super::{Debris, Obstacle};
use crate::arena::Arena;

/// Every obstacle of a battle, and what flies away from those that have broken.
#[derive(Debug, Clone, Default)]
pub(in crate::battle) struct ObstacleSet {
    obstacles: Vec<Obstacle>,
    debris: Vec<Debris>,
    /// Which groups are there, when they take turns.
    turns: Option<GroupTurns>,
}

impl ObstacleSet {
    /// Puts obstacles in an arena.
    pub(in crate::battle) fn new(obstacles: Vec<Obstacle>, arena: &mut Arc<Arena>) -> Self {
        let set = Self {
            obstacles,
            debris: Vec::new(),
            turns: None,
        };
        set.settle(arena);
        set
    }

    /// Makes the groups come and go from now on, only the first ones being there.
    pub(in crate::battle) fn take_turns(&mut self, rules: ObstacleTurns, arena: &mut Arc<Arena>) {
        let turns = GroupTurns::new(rules, self.obstacles.iter().filter_map(Obstacle::group));
        for obstacle in &mut self.obstacles {
            if obstacle.group().is_some_and(|group| !turns.is_there(group)) {
                obstacle.wait();
            }
        }
        self.turns = Some(turns);
        self.settle(arena);
    }

    pub(in crate::battle) fn all(&self) -> &[Obstacle] {
        &self.obstacles
    }

    pub(in crate::battle) fn debris(&self) -> &[Debris] {
        &self.debris
    }

    pub(in crate::battle) fn get(&self, index: usize) -> Option<&Obstacle> {
        self.obstacles.get(index)
    }

    /// Lets a tick pass: those that were broken come back, and the groups take turns.
    pub(in crate::battle) fn advance(&mut self, rules: &DebrisRules, arena: &mut Arc<Arena>) {
        self.change_group();
        let moves: Vec<bool> = self.obstacles.iter_mut().map(Obstacle::advance).collect();
        if moves.contains(&true) {
            self.settle(arena);
        }
        self.debris.retain_mut(|debris| debris.advance(rules, arena));
    }

    /// Makes a group go and another one come when it is time to.
    fn change_group(&mut self) {
        let Some(turns) = &mut self.turns else {
            return;
        };
        let obstacles = &self.obstacles;
        let is_left = |group| {
            let mut members = obstacles
                .iter()
                .filter(|obstacle| obstacle.group() == Some(group));
            members.any(Obstacle::is_there)
        };
        let Some(GroupChange { goes, comes }) = turns.advance(is_left) else {
            return;
        };
        for obstacle in &mut self.obstacles {
            if obstacle.group() == Some(goes) {
                obstacle.leave();
            }
            if obstacle.group() == Some(comes) {
                obstacle.come();
            }
        }
    }

    /// Takes hit points from an obstacle, and tells whether it breaks.
    pub(in crate::battle) fn withstand(&mut self, index: usize, damage: f32, arena: &mut Arc<Arena>) -> bool {
        let Some(obstacle) = self.obstacles.get_mut(index) else {
            return false;
        };
        let has_turns = self.turns.is_some() && obstacle.group().is_some();
        let breaks = obstacle.withstand(damage, has_turns);
        if breaks {
            self.settle(arena);
        }
        breaks
    }

    /// Lets the pieces of an obstacle fly away.
    pub(in crate::battle) fn scatter(&mut self, index: usize, rules: &DebrisRules, chance: &mut Rng) {
        if let Some(obstacle) = self.obstacles.get(index) {
            self.debris.extend(Debris::of((index, obstacle), rules, chance));
        }
    }

    /// Tells the arena where the obstacles are.
    fn settle(&self, arena: &mut Arc<Arena>) {
        let solids = self.obstacles.iter().enumerate();
        let solids = solids.filter_map(|(number, obstacle)| obstacle.solid(number));
        Arc::make_mut(arena).set_standing(solids.collect());
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::borg::combat::{Shape, Volume};
    use capsule_content::definition::obstacle::{
        DebrisPiece, ObstacleDefinition, ObstacleReturn, PlacedObstacle,
    };
    use glam::Vec3;

    use super::*;
    use crate::arena::test_arena::two_floors;
    use crate::battle::ObstaclePhase;

    const WAIT: u32 = 3;

    /// Where the crate of a group stands.
    const APART: f32 = 100.0;

    fn definition(returns: Option<ObstacleReturn>) -> ObstacleDefinition {
        ObstacleDefinition {
            scene: toml::from_str("file = \"crate.arc\"").expect("a valid reference"),
            piece: 0,
            base: None,
            shows_both_sides: false,
            health: 100.0,
            volumes: vec![Volume {
                joint: None,
                centre: [0.0, 20.0, 0.0],
                shape: Shape::Box { half_size: [20.0; 3] },
            }],
            platforms: vec![Volume {
                joint: None,
                centre: [0.0, 20.0, 0.0],
                shape: Shape::Box { half_size: [20.0; 3] },
            }],
            debris: vec![
                DebrisPiece {
                    piece: 2,
                    offset: [0.0; 3],
                },
                DebrisPiece {
                    piece: 3,
                    offset: [0.0, 40.0, 30.0],
                },
            ],
            returns,
        }
    }

    fn placed(across: f32, group: Option<usize>) -> PlacedObstacle {
        PlacedObstacle {
            obstacle: "crate".parse().expect("a valid identifier"),
            position: [across, 0.0, 0.0],
            base_position: [across, 0.0, 0.0],
            turn: 0.0,
            group,
        }
    }

    fn obstacles(returns: Option<ObstacleReturn>) -> (ObstacleSet, Arc<Arena>) {
        let mut arena = Arc::new(two_floors());
        let obstacles = vec![Obstacle::new(definition(returns), &placed(0.0, None))];
        (ObstacleSet::new(obstacles, &mut arena), arena)
    }

    /// A crate that never goes, then one for each of three groups, one of which is there at a time.
    fn groups() -> (ObstacleSet, Arc<Arena>) {
        let returns = ObstacleReturn {
            wait_ticks: WAIT,
            depth: 100.0,
            rise_ticks: 4,
        };
        let mut arena = Arc::new(two_floors());
        let places = [
            (0.0, None),
            (APART, Some(0)),
            (-APART, Some(1)),
            (2.0 * APART, Some(2)),
        ];
        let obstacles =
            places.map(|(across, group)| Obstacle::new(definition(Some(returns)), &placed(across, group)));
        let mut obstacles = ObstacleSet::new(obstacles.into(), &mut arena);
        obstacles.take_turns(ObstacleTurns { groups: 1, ticks: 10 }, &mut arena);
        (obstacles, arena)
    }

    fn rules() -> DebrisRules {
        DebrisRules {
            speeds: vec![10.0],
            rise_ticks: 10.0,
            bounce: 0.5,
            turn: 22.5,
            tilt: 5.0,
            landings: 2,
            rest_ticks: 6,
            ticks: 500,
            blinking_opacity: 0.4,
        }
    }

    fn top(arena: &Arena) -> Option<f32> {
        arena.standing().first()?.top_at(0.0, 0.0)
    }

    #[test]
    fn an_obstacle_stands_until_it_has_no_hit_points_left() {
        let (mut obstacles, mut arena) = obstacles(None);
        assert!(!obstacles.withstand(0, 60.0, &mut arena));
        assert_eq!((obstacles.all()[0].health(), top(&arena)), (40.0, Some(40.0)));
        assert!(obstacles.withstand(0, 60.0, &mut arena));
        assert_eq!(top(&arena), None);
        for _ in 0..1000 {
            obstacles.advance(&rules(), &mut arena);
        }
        assert!(!obstacles.all()[0].is_there());
    }

    #[test]
    fn a_broken_obstacle_rises_from_the_floor() {
        let returns = ObstacleReturn {
            wait_ticks: WAIT,
            depth: 100.0,
            rise_ticks: 4,
        };
        let (mut obstacles, mut arena) = obstacles(Some(returns));
        obstacles.withstand(0, 100.0, &mut arena);
        for _ in 0..WAIT {
            obstacles.advance(&rules(), &mut arena);
            assert_eq!(top(&arena), None);
        }
        for height in [-60.0, -35.0, -10.0, 15.0, 40.0, 40.0] {
            let feet = top(&arena).unwrap_or(height);
            obstacles.advance(&rules(), &mut arena);
            assert_eq!(top(&arena), Some(height));
            // What stands on it goes up with it.
            assert_eq!(arena.platform_under(0.0, 0.0, feet), Some(height));
        }
        assert_eq!(obstacles.all()[0].health(), 100.0);
    }

    #[test]
    fn a_group_sinks_while_the_next_one_rises() {
        let (mut obstacles, mut arena) = groups();
        let there = |obstacles: &ObstacleSet| -> Vec<bool> {
            let all = obstacles.all().iter();
            all.map(Obstacle::is_there).collect()
        };
        let mut advance = |obstacles: &mut ObstacleSet, ticks: usize| {
            (0..ticks).for_each(|_| obstacles.advance(&rules(), &mut arena));
            arena.standing().len()
        };
        assert_eq!(there(&obstacles), [true, true, false, false]);
        assert_eq!(advance(&mut obstacles, 9), 2);
        assert_eq!(advance(&mut obstacles, 1), 3);
        assert_eq!(there(&obstacles), [true, true, true, false]);
        let heights = |obstacles: &ObstacleSet| -> Vec<f32> {
            let all = obstacles.all().iter().take(3);
            all.map(|obstacle| obstacle.placement(1.0).translation.y)
                .collect()
        };
        assert_eq!(heights(&obstacles), [0.0, -25.0, -75.0]);
        assert_eq!(advance(&mut obstacles, 3), 2);
        assert_eq!(there(&obstacles), [true, false, true, false]);
        assert_eq!(heights(&obstacles), [0.0; 3]);
    }

    #[test]
    fn the_next_group_comes_as_soon_as_nothing_of_a_group_is_left() {
        let (mut obstacles, mut arena) = groups();
        assert!(obstacles.withstand(1, 100.0, &mut arena));
        obstacles.advance(&rules(), &mut arena);
        let phases = |obstacles: &ObstacleSet| -> Vec<ObstaclePhase> {
            let all = obstacles.all().iter();
            all.map(Obstacle::phase).collect()
        };
        let expected = [
            ObstaclePhase::Standing,
            ObstaclePhase::Away,
            ObstaclePhase::Rising { ticks: 1 },
            ObstaclePhase::Away,
        ];
        assert_eq!(phases(&obstacles), expected);
        // Whatever has no group comes back by itself.
        assert!(obstacles.withstand(0, 100.0, &mut arena));
        (0..8).for_each(|_| obstacles.advance(&rules(), &mut arena));
        assert_eq!(phases(&obstacles)[0], ObstaclePhase::Standing);
    }

    #[test]
    fn the_pieces_of_an_obstacle_fly_away_then_lie_still() {
        let (mut obstacles, mut arena) = obstacles(None);
        obstacles.withstand(0, 100.0, &mut arena);
        obstacles.scatter(0, &rules(), &mut Rng::with_seed(0));
        let places = |obstacles: &ObstacleSet| -> Vec<Vec3> {
            let debris = obstacles.debris().iter();
            debris
                .map(|debris| debris.placement(1.0).translation.into())
                .collect()
        };
        assert_eq!(places(&obstacles), [Vec3::ZERO, Vec3::new(0.0, 40.0, 30.0)]);
        obstacles.advance(&rules(), &mut arena);
        assert_eq!(places(&obstacles), [Vec3::Y * 10.0, Vec3::new(0.0, 48.0, 36.0)]);
        let ticks = (0..1000).take_while(|_| {
            obstacles.advance(&rules(), &mut arena);
            !obstacles.debris().is_empty()
        });
        assert!((20..200).contains(&ticks.count()));
    }
}
