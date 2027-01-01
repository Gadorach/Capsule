use capsule_content::definition::effect::{EffectSpray, ThrownPiece};
use fastrand::Rng;
use glam::{Quat, Vec3};

use super::chance::between;
use super::turn::{any_angles, shared_turn, turned};
use crate::luck::Draw;

/// A piece an effect has thrown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Particle {
    /// Position of its piece in the scene.
    pub(super) piece: usize,
    /// Where it leaves from, along the axes of the effect.
    pub(super) origin: Vec3,
    /// Whether it is turned as the effect is.
    pub(super) is_aligned: bool,
    /// Its way, of length 1.
    pub(super) way: Vec3,
    /// Distance from where it leaves.
    pub(super) distance: f32,
    /// This distance a tick ago.
    pub(super) previous_distance: f32,
    /// Distance it covers in the next tick.
    speed: f32,
    /// What each tick adds to this distance.
    gain: f32,
    /// How far it has fallen from its way.
    pub(super) fallen: f32,
    /// This distance a tick ago.
    pub(super) previous_fallen: f32,
    /// Distance it falls in the next tick.
    fall_speed: f32,
    /// How it is turned, in degrees around each axis.
    pub(super) angles: Vec3,
    /// How much it turns in each tick.
    pub(super) spin: Vec3,
    /// Distance where it starts to fade.
    pub(super) limit: f32,
    /// What its size is multiplied by.
    pub(super) size: f32,
    /// What its length is multiplied by when it appears.
    pub(super) length: f32,
    /// Share of it that is seen.
    pub(super) opacity: f32,
    /// This share a tick ago.
    pub(super) previous_opacity: f32,
    /// Ticks since it has appeared.
    ticks: u32,
}

impl Particle {
    /// A piece that has just been thrown.
    pub(super) fn new(spray: &EffectSpray, chance: &mut Rng) -> Self {
        let speed = chance.pick(&spray.speed_choices).copied();
        let speed = speed.unwrap_or_else(|| between(spray.speeds, chance));
        let tumble = spray.tumble.map(|tumble| {
            let turned = [0, 1, 2].map(|axis| tumble.axes.contains(&axis));
            (any_angles(turned, chance), shared_turn(tumble, chance))
        });
        let (angles, spin) = tumble.unwrap_or_default();
        Self {
            piece: chance.pick(&spray.choices).copied().unwrap_or(spray.piece),
            origin: Vec3::ZERO,
            is_aligned: false,
            way: turned(any_angles(spray.any_turn, chance)) * Vec3::Z,
            distance: spray.start,
            previous_distance: spray.start,
            speed,
            gain: speed * spray.gain,
            fallen: 0.0,
            previous_fallen: 0.0,
            fall_speed: 0.0,
            angles,
            spin,
            limit: between(spray.distances, chance),
            size: between(spray.sizes, chance),
            length: spray.trail.map_or(1.0, |trail| between(trail.lengths, chance)),
            opacity: 1.0,
            previous_opacity: 1.0,
            ticks: 0,
        }
    }

    /// A piece that has just been thrown from a place of its own.
    pub(super) fn thrown(spray: &EffectSpray, thrown: ThrownPiece, chance: &mut Rng) -> Self {
        let origin = Vec3::from(thrown.place);
        Self {
            piece: thrown.piece,
            origin,
            is_aligned: true,
            way: origin.normalize_or_zero(),
            angles: Vec3::ZERO,
            ..Self::new(spray, chance)
        }
    }

    /// Where it is around the centre of the effect, at some distance from where it leaves and below its way.
    pub(super) fn place(&self, turn: Quat, [distance, fallen]: [f32; 2]) -> Vec3 {
        turn * self.origin + self.way * distance - Vec3::Y * fallen
    }

    /// Goes on for one tick, and tells whether it is still seen.
    pub(super) fn advance(&mut self, spray: &EffectSpray) -> bool {
        self.ticks += 1;
        self.previous_distance = self.distance;
        self.previous_opacity = self.opacity;
        self.distance += self.speed;
        self.speed += self.gain;
        self.previous_fallen = self.fallen;
        self.fallen += self.fall_speed;
        self.fall_speed += spray.fall;
        self.angles += self.spin;
        if self.distance >= self.limit {
            self.opacity -= spray.fading;
        }
        if let (Some(from), Some(last)) = (spray.fades_from, spray.ticks) {
            let left = last.saturating_sub(self.ticks) as f32;
            self.opacity = self.opacity.min(left / last.saturating_sub(from).max(1) as f32);
        }
        self.opacity > 0.0 && spray.ticks.is_none_or(|ticks| self.ticks < ticks)
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::effect::SharedSpin;

    use super::*;

    fn spray() -> EffectSpray {
        EffectSpray {
            start: 5.0,
            speeds: [10.0, 10.0],
            gain: 0.5,
            distances: [25.0, 25.0],
            fading: 0.4,
            sizes: [2.0, 3.0],
            ..EffectSpray::default()
        }
    }

    #[test]
    fn a_piece_goes_faster_then_fades_once_it_is_far_enough() {
        let spray = spray();
        let mut particle = Particle::new(&spray, &mut Rng::with_seed(1));
        assert_eq!((particle.way, particle.distance), (Vec3::Z, 5.0));
        assert!((2.0..=3.0).contains(&particle.size));
        let mut seen = Vec::new();
        while particle.advance(&spray) {
            seen.push((particle.distance, particle.opacity));
        }
        assert_eq!(seen[0], (15.0, 1.0));
        assert_eq!(seen[1].0, 30.0);
        assert_eq!(seen.len(), 3, "{seen:?}");
    }

    #[test]
    fn a_piece_falls_faster_and_faster_while_it_tumbles() {
        let spray = EffectSpray {
            choices: vec![7, 9],
            fall: 2.0,
            tumble: Some(SharedSpin {
                turn: 10.0,
                axes: [0, 1],
            }),
            distances: [1000.0, 1000.0],
            ..spray()
        };
        let mut particle = Particle::new(&spray, &mut Rng::with_seed(1));
        assert!([7, 9].contains(&particle.piece));
        let start = particle.angles;
        let fallen = [1, 2, 3].map(|_| {
            assert!(particle.advance(&spray));
            particle.fallen
        });
        assert_eq!(fallen, [0.0, 2.0, 6.0]);
        let turned = particle.angles - start;
        assert!((turned.x.abs() + turned.y.abs() - 30.0).abs() < 1e-3 && turned.z == 0.0);
    }

    #[test]
    fn a_piece_can_have_a_limited_time() {
        let spray = EffectSpray {
            ticks: Some(2),
            distances: [1000.0, 1000.0],
            ..spray()
        };
        let mut particle = Particle::new(&spray, &mut Rng::with_seed(1));
        assert!(particle.advance(&spray));
        assert!(!particle.advance(&spray));
    }
}
