//! Per-view visibility of scenery. Geometry and collision stay untouched;
//! the display substitutes a black surface for each obstructing piece.
use super::{Frame, Model};
use crate::pipeline::Sight;
use capsule_content::definition::StageDefinition;
use capsule_model::skeleton::Joint;
use capsule_simulation::{battle::Battle, contact::ConvexVolume};
use glam::Vec3;
mod surfaces;
use surfaces::Surfaces;

// Radius enclosing the corners of the 8-unit near plane at the widest
// battle field of view. The eye itself can still be outside a clipped wall.
const NEAR: f32 = 11.;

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

// Clip the extension to the camera subject's vicinity. A distant enemy
// standing next to a wall cannot make that wall transparent on our screen.
struct Lines {
    eye: Vec3,
    low: Vec3,
    high: Vec3,
    player: ConvexVolume,
    near: ConvexVolume,
    rays: [(Vec3, Vec3); 3],
    lock: Option<(ConvexVolume, ConvexVolume)>,
}

impl Lines {
    fn new(eye: Vec3, sight: Sight) -> Self {
        let p = sight.player;
        let mut low = (eye - NEAR).min(p);
        let mut high = (eye + NEAR).max(p);
        let mut rays = [(eye, p); 3];
        let near = ConvexVolume::new(
            &capsule_content::definition::borg::combat::Volume {
                joint: None,
                centre: eye.into(),
                shape: capsule_content::definition::borg::combat::Shape::Sphere { radius: NEAR },
            },
            &glam::Affine3A::IDENTITY,
            1.,
        );
        let lock = sight.enemy.filter(|&t| (t - eye).dot(p - eye) > 0.).map(|t| {
            let end = p + (t - p).clamp_length_max(sight.reach);
            let visible = eye + (t - eye).clamp_length_max(eye.distance(p) + sight.reach);
            rays[1] = (eye, visible);
            rays[2] = (p, end);
            low = low.min(end).min(visible);
            high = high.max(end).max(visible);
            (ConvexVolume::segment(eye, visible), ConvexVolume::segment(p, end))
        });
        Self {
            eye,
            low,
            high,
            player: ConvexVolume::segment(eye, p),
            near,
            rays,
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
            if self.eye.cmpge(v.low - NEAR).all()
                && self.eye.cmple(v.high + NEAR).all()
                && v.volume.contact(&self.near).is_some()
            {
                // Near faces are partially clipped. Draw either side.
                return Some(0);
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
    surfaces: Surfaces,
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
            surfaces: Surfaces::new(stage, model),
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
        if scene.under_floor
            && let Some(slot) = self.ground.and_then(|i| self.pieces.get_mut(i))
        {
            *slot = Some(0);
            self.active = true;
        }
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
        self.active |= self.surfaces.mark(&lines, &mut self.pieces);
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
        assert_eq!(other.blocked(&block(-380.)), Some(0));
        assert_eq!(other.blocked(&block(-400.)), None);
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

    #[test]
    #[ignore = "requires CAPSULE_DISC and CAPSULE_CACHE"]
    fn stair_risers_and_floor_use_only_this_views_rays() -> anyhow::Result<()> {
        let disc = std::env::var_os("CAPSULE_DISC").unwrap();
        let cache = std::env::var_os("CAPSULE_CACHE").unwrap();
        let game = crate::game::Game::load(
            crate::paths(disc.into(), "../../content"),
            std::path::Path::new(&cache),
        )?;
        let scene = game.start(game.defaults(), 42)?;
        assert_eq!(scene.stage_id.as_str(), "st00");
        let definition = &game.library.stages[&scene.stage_id];
        // The four risers use an intensity image as a mix of blue and white.
        // Neither the black texels nor their zero alpha describe the final wall.
        for part in 3..=6 {
            let material = scene
                .stage
                .meshes
                .iter()
                .filter(|m| m.part == part)
                .map(|m| &scene.stage.materials[m.material])
                .find(|m| m.blend == super::super::BlendMode::Opaque)
                .unwrap();
            let layer = &material.layers[0];
            let texture = &scene.stage.textures[layer.texture];
            let pixels =
                super::super::TerrainImage::colour(layer.alpha).pixels(&texture.pixels, layer.recolouring);
            assert!(pixels.chunks_exact(4).all(|p| p[3] == 255));
            assert!(pixels.chunks_exact(4).any(|p| p == [74, 154, 229, 255]));
            assert!(pixels.chunks_exact(4).any(|p| p == [255; 4]));
        }
        let mut veil = Veil::new(definition, &scene.stage, &scene.battle);
        let floor = definition.ground.unwrap();
        let mut f = Frame::default();
        let player = Vec3::new(1800., 200., -1600.);
        f.eye = player + Vec3::Z * 350.;
        f.sight = Some(Sight {
            player,
            enemy: Some(player - Vec3::Z * 600.),
            reach: 350.,
        });
        veil.update(&f);
        assert!(veil.stage(3).is_some());
        assert_eq!(veil.stage(floor), None);
        f.sight.as_mut().unwrap().enemy = None;
        veil.update(&f);
        assert_eq!(veil.stage(3), None);
        f.eye = player - Vec3::Z * 300.;
        veil.update(&f);
        assert!(veil.stage(3).is_some());
        f.eye = Vec3::new(0., 300., 400.);
        f.sight = Some(Sight {
            player: Vec3::Y * 100.,
            enemy: Some(Vec3::NEG_Y * 100.),
            reach: 350.,
        });
        veil.update(&f);
        assert!(veil.stage(floor).is_some());
        f.sight.as_mut().unwrap().enemy = None;
        veil.update(&f);
        assert_eq!(veil.stage(floor), None);
        f.eye.y = -50.;
        veil.update(&f);
        assert!(veil.stage(floor).is_some());

        // The title demo has no player. Put its camera just above the
        // floor and then behind the stairs, looking at the current fighter.
        let mut plan = game.demonstration(42)?;
        plan.stage = scene.stage_id.clone();
        plan.obstacles = None;
        let mut demo = game.deploy(plan, 42, true)?;
        crate::game::demonstration::Audience::start(&mut demo, 42, 3436, 60)?;
        assert!(demo.player().is_none());
        let mut history = Default::default();
        let mut veil = Veil::new(definition, &demo.stage, &demo.battle);
        demo.camera.eye = Vec3::Y * 5.;
        f.capture(&demo, &mut history);
        assert!(f.sight.is_some() && !f.under_floor);
        veil.update(&f);
        assert!(veil.stage(floor).is_some());
        let centre = f.sight.unwrap().player;
        let wall = player - Vec3::Z * 200.;
        demo.camera.eye = wall + (wall - centre).normalize_or_zero() * 80.;
        f.capture(&demo, &mut history);
        veil.update(&f);
        assert!(veil.stage(3).is_some());
        Ok(())
    }
}
