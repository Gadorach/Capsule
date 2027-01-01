//! Per-view visibility of scenery. Geometry and collision stay untouched;
//! the display substitutes a black surface for each obstructing piece.
use super::{Frame, Model};
use crate::pipeline::Sight;
use capsule_content::definition::StageDefinition;
use capsule_model::skeleton::Joint;
use capsule_simulation::{battle::Battle, contact::ConvexVolume};
use glam::Vec3;

struct Solid {
    volume: ConvexVolume,
    low: Vec3,
    high: Vec3,
}

impl Solid {
    fn new(volume: ConvexVolume) -> Self {
        let (low, high) = volume.bounds();
        Self { volume, low, high }
    }
}

// Clip the extension to the local player's vicinity. A distant enemy
// standing next to a wall cannot make that wall transparent on our screen.
struct Lines {
    eye: Vec3,
    low: Vec3,
    high: Vec3,
    player: ConvexVolume,
    lock: Option<(ConvexVolume, ConvexVolume)>,
}

impl Lines {
    fn new(eye: Vec3, sight: Sight) -> Self {
        let p = sight.player;
        let mut low = eye.min(p);
        let mut high = eye.max(p);
        let lock = sight.enemy.filter(|&t| (t - eye).dot(p - eye) > 0.).map(|t| {
            let end = p + (t - p).clamp_length_max(sight.reach);
            let visible = eye + (t - eye).clamp_length_max(eye.distance(p) + sight.reach);
            low = low.min(end).min(visible);
            high = high.max(end).max(visible);
            (ConvexVolume::segment(eye, visible), ConvexVolume::segment(p, end))
        });
        Self {
            eye,
            low,
            high,
            player: ConvexVolume::segment(eye, p),
            lock,
        }
    }

    // Cull the far faces of a solid outside the camera, or its near faces
    // if it surrounds the eye. Check the inexpensive cached bounds first.
    fn blocked(&self, volumes: &[Solid]) -> Option<i32> {
        let mut hidden = false;
        for v in volumes {
            if self.low.cmpgt(v.high).any() || self.high.cmplt(v.low).any() {
                continue;
            }
            if self.eye.cmpge(v.low).all()
                && self.eye.cmple(v.high).all()
                && v.volume.contact(&ConvexVolume::point(self.eye)).is_some()
            {
                return Some(-1);
            }
            hidden = hidden
                || v.volume.contact(&self.player).is_some()
                || self
                    .lock
                    .as_ref()
                    .is_some_and(|(a, b)| v.volume.contact(a).is_some() || v.volume.contact(b).is_some());
        }
        hidden.then_some(1)
    }
}

struct Obstacle {
    solids: Vec<Solid>,
    initial: Vec3,
    both: bool,
    opacity: f32,
    cull: i32,
}

pub(super) struct Veil {
    decor: Vec<(usize, Vec<Solid>)>,
    ground: Option<usize>,
    pieces: Vec<Option<i32>>,
    obstacles: Vec<Obstacle>,
    tick: u64,
    pub active: bool,
}

impl Veil {
    pub fn new(stage: &StageDefinition, model: &Model, battle: &Battle) -> Self {
        let decor: Vec<_> = stage
            .decor
            .iter()
            .filter_map(|d| {
                let root = model
                    .skeleton
                    .joints
                    .iter()
                    .find(|j| j.part == d.piece && j.parent.is_none())?;
                let place = Joint::transform(root.translation, root.rotation, root.scale);
                let volumes = d
                    .volumes
                    .iter()
                    .map(|v| Solid::new(ConvexVolume::new(v, &place, 1.)))
                    .collect();
                Some((d.piece, volumes))
            })
            .collect();
        let count = model.meshes.iter().map(|m| m.part + 1).max().unwrap_or(0);
        let obstacles: Vec<_> = battle
            .obstacles()
            .iter()
            .map(|o| {
                let def = o.definition();
                let place = o.placement(1.);
                Obstacle {
                    solids: def
                        .volumes
                        .iter()
                        .map(|v| Solid::new(ConvexVolume::new(v, &place, 1.)))
                        .collect(),
                    initial: place.translation.into(),
                    both: def.shows_both_sides,
                    opacity: 1.,
                    cull: 1,
                }
            })
            .collect();
        checkpoint!(
            "Camera visibility: {} scenery pieces, {} obstacles",
            decor.len(),
            obstacles.len()
        );
        Self {
            decor,
            ground: stage.ground,
            pieces: vec![None; count],
            obstacles,
            tick: 0,
            active: false,
        }
    }

    pub fn update(&mut self, scene: &Frame) {
        self.pieces.fill(None);
        self.active = false;
        let elapsed = scene.timing.ticks.saturating_sub(self.tick).min(64) as f32;
        self.tick = scene.timing.ticks;
        let Some(sight) = scene.sight else {
            for o in &mut self.obstacles {
                o.opacity = 1.;
            }
            return;
        };
        let lines = Lines::new(scene.eye, sight);
        for (piece, volumes) in &self.decor {
            if let Some(slot) = self.pieces.get_mut(*piece)
                && let Some(cull) = lines.blocked(volumes)
            {
                *slot = Some(cull);
                self.active = true;
            }
        }
        if scene.under_floor
            && let Some(slot) = self.ground.and_then(|i| self.pieces.get_mut(i))
        {
            *slot = Some(0);
            self.active = true;
        }
        for &(index, placement, _) in &scene.obstacles {
            let o = &mut self.obstacles[index];
            // Sinking and returning obstacles translate with a fixed rotation.
            // Move the rays back by that displacement and reuse their solids.
            let delta = Vec3::from(placement.translation) - o.initial;
            let blocked = if delta == Vec3::ZERO {
                lines.blocked(&o.solids)
            } else {
                Lines::new(
                    scene.eye - delta,
                    Sight {
                        player: sight.player - delta,
                        enemy: sight.enemy.map(|v| v - delta),
                        ..sight
                    },
                )
                .blocked(&o.solids)
            };
            if let Some(cull) = blocked {
                o.cull = if o.both { 0 } else { cull };
            }
            o.opacity = faded(o.opacity, blocked.is_some(), elapsed);
            self.active |= o.opacity < 1.;
        }
    }

    pub fn stage(&self, part: usize) -> Option<i32> {
        self.pieces.get(part).copied().flatten()
    }

    pub fn obstacle(&self, index: usize) -> Option<(f32, i32)> {
        let o = &self.obstacles[index];
        (o.opacity < 1.).then_some((o.opacity, o.cull))
    }
}

fn faded(opacity: f32, hidden: bool, ticks: f32) -> f32 {
    if hidden {
        if opacity > 0.5 {
            0.5
        } else {
            (opacity - 0.0075 * ticks).max(0.25)
        }
    } else if opacity < 0.5 {
        (opacity + 0.0075 * ticks).min(0.5)
    } else {
        1.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use capsule_content::definition::borg::combat::{Shape, Volume};
    use glam::Affine3A;

    fn block(z: f32) -> [Solid; 1] {
        let v = Volume {
            joint: None,
            centre: [0., 0., z],
            shape: Shape::Box { half_size: [25.; 3] },
        };
        [Solid::new(ConvexVolume::new(&v, &Affine3A::IDENTITY, 1.))]
    }

    #[test]
    fn a_local_lock_reveals_only_nearby_blockers_in_its_own_view() {
        let sight = Sight {
            player: Vec3::ZERO,
            enemy: Some(Vec3::Z * 900.),
            reach: 350.,
        };
        let eye = -Vec3::Z * 350.;
        let own = Lines::new(eye, sight);
        assert_eq!(own.blocked(&block(-180.)), Some(1));
        assert_eq!(own.blocked(&block(-350.)), Some(-1));
        assert_eq!(own.blocked(&block(180.)), Some(1));
        assert_eq!(own.blocked(&block(850.)), None);
        let other = Lines::new(eye, Sight { enemy: None, ..sight });
        assert_eq!(other.blocked(&block(180.)), None);
        assert_eq!(own.blocked(&block(180.)), Some(1));
    }

    #[test]
    fn an_obstacle_fades_and_returns_to_normal() {
        let mut opacity = faded(1., true, 1.);
        assert_eq!(opacity, 0.5);
        opacity = faded(opacity, true, 50.);
        assert_eq!(opacity, 0.25);
        for _ in 0..36 {
            opacity = faded(opacity, false, 1.);
        }
        assert_eq!(opacity, 1.);
    }
}
