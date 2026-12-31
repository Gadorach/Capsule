use std::fmt::{self, Formatter};

use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::obstacle::{ObstacleDefinition, PlacedObstacle};
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use glam::{Affine3A, Quat, Vec3};

use super::ObstaclePhase;
use crate::arena::{StandingPlatform, StandingSolid};
use crate::battle::BattleError;
use crate::contact::ConvexVolume;

/// An obstacle keeps the size of its definition.
const SCALE: f32 = 1.0;

/// Something that stands on the stage and can be broken.
#[derive(Clone, PartialEq)]
pub struct Obstacle {
    definition: ObstacleDefinition,
    turn: Quat,
    position: Vec3,
    base_position: Vec3,
    health: f32,
    phase: ObstaclePhase,
    /// How far it has risen in the last tick, which is less than nothing when it sinks.
    rise: f32,
    /// Ticks since the last hit on it, if it has been hit.
    ticks_since_hit: Option<u32>,
    /// The group it comes and goes with, if it has one.
    group: Option<usize>,
}

impl fmt::Debug for Obstacle {
    /// Writes what changes, all of it.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self {
            definition: _,
            turn: _,
            position,
            base_position: _,
            health,
            phase,
            rise,
            ticks_since_hit,
            group: _,
        } = self;
        formatter
            .debug_tuple("Obstacle")
            .field(position)
            .field(health)
            .field(phase)
            .field(rise)
            .field(ticks_since_hit)
            .finish()
    }
}

impl Obstacle {
    /// The obstacles of one of the lists of a stage, or none when the stage does not have this list.
    ///
    /// # Errors
    /// Fails when an obstacle is not defined.
    pub fn of_list(
        library: &ContentLibrary,
        stage: &DefinitionId,
        list: usize,
    ) -> Result<Vec<Self>, BattleError> {
        let lists = library.stages.get(stage).map(|stage| &stage.obstacles);
        let placed = lists.and_then(|lists| lists.get(list)).into_iter().flatten();
        placed
            .map(|placed| {
                let definition = library.obstacles.get(&placed.obstacle);
                let definition = definition.ok_or_else(|| BattleError::UnknownDefinition {
                    key: DefinitionKey {
                        kind: DefinitionKind::Obstacle,
                        id: placed.obstacle.clone(),
                    },
                })?;
                Ok(Self::new(definition.clone(), placed))
            })
            .collect()
    }

    /// An obstacle that stands at its place.
    #[must_use]
    pub fn new(definition: ObstacleDefinition, placed: &PlacedObstacle) -> Self {
        Self {
            turn: Quat::from_rotation_y(placed.turn.to_radians()),
            position: placed.position.into(),
            base_position: placed.base_position.into(),
            health: definition.health,
            phase: ObstaclePhase::Standing,
            rise: 0.0,
            ticks_since_hit: None,
            group: placed.group,
            definition,
        }
    }

    /// What it is.
    #[must_use]
    pub const fn definition(&self) -> &ObstacleDefinition {
        &self.definition
    }

    /// Hit points left.
    #[must_use]
    pub const fn health(&self) -> f32 {
        self.health
    }

    /// What it does.
    #[must_use]
    pub const fn phase(&self) -> ObstaclePhase {
        self.phase
    }

    /// The group it comes and goes with, if it has one.
    #[must_use]
    pub const fn group(&self) -> Option<usize> {
        self.group
    }

    /// Whether it is there, at its place or on its way.
    #[must_use]
    pub const fn is_there(&self) -> bool {
        !matches!(self.phase, ObstaclePhase::Broken { .. } | ObstaclePhase::Away)
    }

    /// Ticks since the last hit on it, if it has been hit since it stands.
    #[must_use]
    pub const fn ticks_since_hit(&self) -> Option<u32> {
        self.ticks_since_hit
    }

    /// Where it stands when nothing has broken it.
    #[must_use]
    pub const fn position(&self) -> Vec3 {
        self.position
    }

    /// Its transform to the world, `share` of the last tick having passed.
    #[must_use]
    pub fn placement(&self, share: f32) -> Affine3A {
        let depth = self.depth() + self.rise * (1.0 - share);
        Affine3A::from_rotation_translation(self.turn, self.position - Vec3::Y * depth)
    }

    /// The transform of what lies on the floor under it, as long as it stands.
    #[must_use]
    pub fn base_placement(&self) -> Option<Affine3A> {
        let stands = self.phase == ObstaclePhase::Standing;
        stands.then(|| Affine3A::from_rotation_translation(self.turn, self.base_position))
    }

    /// How far under its place it is.
    fn depth(&self) -> f32 {
        match (self.phase, self.definition.returns) {
            (ObstaclePhase::Rising { ticks }, Some(returns)) => {
                let left = returns.rise_ticks.saturating_sub(ticks);
                returns.depth * left as f32 / returns.rise_ticks.max(1) as f32
            }
            (ObstaclePhase::Sinking { ticks }, Some(returns)) => {
                returns.depth * ticks as f32 / returns.rise_ticks.max(1) as f32
            }
            _ => 0.0,
        }
    }

    /// Lets a tick pass, and tells whether the obstacle is not where it was.
    pub(super) fn advance(&mut self) -> bool {
        self.ticks_since_hit = self.ticks_since_hit.map(|ticks| ticks.saturating_add(1));
        let (was_there, depth, rise) = (self.is_there(), self.depth(), self.rise);
        self.phase = self.next_phase();
        self.rise = 0.0;
        if self.is_there() && !was_there {
            self.health = self.definition.health;
            self.ticks_since_hit = None;
        } else {
            self.rise = depth - self.depth();
        }
        was_there != self.is_there() || rise != 0.0 || self.rise != 0.0
    }

    /// Stays under the floor until its group comes.
    pub(super) const fn wait(&mut self) {
        self.phase = ObstaclePhase::Away;
    }

    /// Comes with its group, whole again.
    pub(super) fn come(&mut self) {
        self.health = self.definition.health;
        self.ticks_since_hit = None;
        self.rise = 0.0;
        self.phase = if self.definition.returns.is_some() {
            ObstaclePhase::Rising { ticks: 0 }
        } else {
            ObstaclePhase::Standing
        };
    }

    /// Goes with its group, if it is still there.
    pub(super) fn leave(&mut self) {
        self.phase = match (self.phase, self.definition.returns) {
            (ObstaclePhase::Standing, Some(_)) => ObstaclePhase::Sinking { ticks: 0 },
            (ObstaclePhase::Rising { ticks }, Some(returns)) => ObstaclePhase::Sinking {
                ticks: returns.rise_ticks.saturating_sub(ticks),
            },
            (phase @ ObstaclePhase::Sinking { .. }, _) => phase,
            _ => ObstaclePhase::Away,
        };
    }

    fn next_phase(&self) -> ObstaclePhase {
        match (self.phase, self.definition.returns) {
            (ObstaclePhase::Broken { ticks_left: Some(0) }, _) => ObstaclePhase::Rising { ticks: 0 },
            (
                ObstaclePhase::Broken {
                    ticks_left: Some(ticks),
                },
                _,
            ) => ObstaclePhase::Broken {
                ticks_left: Some(ticks - 1),
            },
            (ObstaclePhase::Rising { ticks }, Some(returns)) if ticks + 1 < returns.rise_ticks => {
                ObstaclePhase::Rising { ticks: ticks + 1 }
            }
            (ObstaclePhase::Rising { .. }, _) => ObstaclePhase::Standing,
            (ObstaclePhase::Sinking { ticks }, Some(returns)) if ticks + 1 < returns.rise_ticks => {
                ObstaclePhase::Sinking { ticks: ticks + 1 }
            }
            (ObstaclePhase::Sinking { .. }, _) => ObstaclePhase::Away,
            (phase, _) => phase,
        }
    }

    /// Takes hit points, and tells whether it breaks.
    ///
    /// With `has_turns`, it only comes back with its group.
    pub(super) fn withstand(&mut self, damage: f32, has_turns: bool) -> bool {
        if !self.is_there() {
            return false;
        }
        self.health = (self.health - damage).max(0.0);
        self.ticks_since_hit = Some(0);
        let breaks = self.health == 0.0;
        if breaks {
            let returns = self.definition.returns.filter(|_| !has_turns);
            self.rise = 0.0;
            self.phase = ObstaclePhase::Broken {
                ticks_left: returns.map(|returns| returns.wait_ticks),
            };
        }
        breaks
    }

    /// What it fills, or nothing once it is broken.
    #[must_use]
    pub fn volumes(&self) -> Vec<ConvexVolume> {
        if !self.is_there() {
            return Vec::new();
        }
        let placement = self.placement(1.0);
        let volumes = self.definition.volumes.iter();
        volumes
            .map(|volume| ConvexVolume::new(volume, &placement, SCALE))
            .collect()
    }

    /// What the arena knows of it, `number` being its own among the obstacles.
    pub(super) fn solid(&self, number: usize) -> Option<StandingSolid> {
        let placement = self.placement(1.0);
        let platforms = self.definition.platforms.iter();
        let volumes = &self.definition.volumes;
        self.is_there().then(|| StandingSolid {
            number,
            volumes: self.volumes(),
            bases: platforms
                .clone()
                .map(|platform| volumes.iter().position(|volume| volume == platform))
                .collect(),
            platforms: platforms
                .map(|platform| StandingPlatform::new(platform, &placement, SCALE).risen(self.rise.max(0.0)))
                .collect(),
        })
    }
}
