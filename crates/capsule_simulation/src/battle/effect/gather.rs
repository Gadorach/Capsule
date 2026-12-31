use capsule_content::definition::effect::EffectGather;
use fastrand::Rng;
use glam::{Affine3A, Mat3, Vec3};

use super::EffectSight;
use super::chance::between;
use super::scattered::ScatterScene;
use super::turn::turned;

/// Distance from the centre where a piece starts again.
const REACHED: f32 = 1.0;
/// Limits of the angles a piece comes from when it can come from anywhere, around X then around Y.
const ANY_WAY: [[f32; 2]; 2] = [[0.0, 360.0]; 2];

/// The pieces that rush to an effect.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Gather {
    comers: Vec<Comer>,
}

/// A piece that rushes to an effect.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Comer {
    /// Where it comes from, seen from the centre, at a distance of 1.
    side: Vec3,
    /// Distance it has appeared at.
    start: f32,
    distance: f32,
    previous_distance: f32,
    length: f32,
    /// Its width when it has appeared.
    width: f32,
    opacity: f32,
    previous_opacity: f32,
}

impl Comer {
    fn new(gather: &EffectGather, distances: [f32; 2], chance: &mut Rng) -> Self {
        let start = between(distances, chance);
        let [x, y] = gather
            .angles
            .unwrap_or(ANY_WAY)
            .map(|limits| between(limits, chance));
        Self {
            side: turned(Vec3::new(x, y, 0.0)) * Vec3::Z,
            start,
            distance: start,
            previous_distance: start,
            length: between(gather.lengths, chance),
            width: between(gather.widths, chance),
            opacity: 0.0,
            previous_opacity: 0.0,
        }
    }

    /// Goes nearer, and tells whether it is not there yet.
    fn advance(&mut self, gather: &EffectGather) -> bool {
        self.previous_distance = self.distance;
        self.previous_opacity = self.opacity;
        self.opacity = (self.opacity + gather.appearing).min(1.0);
        self.distance -= gather.speed;
        self.distance >= REACHED
    }
}

impl Gather {
    /// The pieces of an effect that has just appeared.
    pub(super) fn new(gather: &EffectGather, chance: &mut Rng) -> Self {
        let (count, distances) = gather
            .arrivals
            .map_or((gather.count, gather.first_distances), |arrivals| {
                (arrivals.min(gather.count), gather.distances)
            });
        let comers = (0..count).map(|_| Comer::new(gather, distances, chance));
        Self {
            comers: comers.collect(),
        }
    }

    /// Goes on for one tick, `is_made` telling whether something still makes the effect.
    pub(super) fn advance(&mut self, gather: &EffectGather, is_made: bool, chance: &mut Rng) {
        self.comers.retain_mut(|comer| comer.advance(gather));
        if is_made {
            let missing = gather.count.saturating_sub(self.comers.len());
            let arriving = missing.min(gather.arrivals.unwrap_or(missing));
            let comers = (0..arriving).map(|_| Comer::new(gather, gather.distances, chance));
            self.comers.extend(comers);
        }
    }

    /// Whether none of its pieces is on its way.
    pub(super) const fn is_over(&self) -> bool {
        self.comers.is_empty()
    }

    /// Its pieces.
    pub(super) fn sights<'a>(
        &'a self,
        gather: &'a EffectGather,
        scene: &'a ScatterScene,
    ) -> impl Iterator<Item = EffectSight> + 'a {
        self.comers.iter().map(move |comer| {
            let distance = scene.between(comer.previous_distance, comer.distance);
            let side = scene.turn * comer.side;
            let place = scene.centre + side * distance * scene.size;
            let axes = gather.steady_size.map_or_else(
                || {
                    let stretch = Vec3::new(comer.length, comer.width * distance / comer.start, 1.0);
                    scene.along(-side, place) * Mat3::from_diagonal(stretch * scene.size)
                },
                |size| Mat3::from_diagonal(Vec3::splat(size * scene.size)),
            );
            EffectSight {
                piece: gather.piece,
                frame: gather.frame.unwrap_or(scene.team_frame),
                opacity: scene.between(comer.previous_opacity, comer.opacity),
                placement: Affine3A::from_mat3_translation(axes, place),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use glam::Quat;

    use super::*;
    use crate::battle::effect::Viewer;

    const GATHER: EffectGather = EffectGather {
        piece: 7,
        frame: None,
        count: 1,
        arrivals: None,
        angles: None,
        first_distances: [100.0, 100.0],
        distances: [400.0, 400.0],
        speed: 40.0,
        steady_size: None,
        lengths: [30.0, 30.0],
        widths: [8.0, 8.0],
        appearing: 0.25,
        finishes: false,
    };

    fn scene() -> ScatterScene {
        ScatterScene {
            centre: Vec3::ZERO,
            turn: Quat::IDENTITY,
            size: 1.0,
            team_frame: 1.0,
            viewer: Viewer {
                eye: Vec3::new(10.0, 900.0, 50.0),
                height: Vec3::Y,
            },
            share: 1.0,
        }
    }

    #[test]
    fn a_piece_comes_nearer_and_thinner_then_starts_again_from_elsewhere() {
        let chance = &mut Rng::with_seed(4);
        let mut gather = Gather::new(&GATHER, chance);
        let scene = scene();
        let seen = |gather: &Gather| {
            let sight = gather.sights(&GATHER, &scene).next().unwrap();
            let axes = sight.placement.matrix3;
            let place = Vec3::from(sight.placement.translation);
            let points_inwards = Vec3::from(axes.x_axis).dot(place) < 0.0;
            let numbers = [place.length(), axes.x_axis.length(), axes.y_axis.length()];
            (numbers.map(f32::round), sight.opacity, points_inwards)
        };
        assert_eq!(seen(&gather), ([100.0, 30.0, 8.0], 0.0, true));
        gather.advance(&GATHER, true, chance);
        assert_eq!(seen(&gather), ([60.0, 30.0, 5.0], 0.25, true));
        gather.advance(&GATHER, true, chance);
        gather.advance(&GATHER, true, chance);
        assert_eq!(seen(&gather), ([400.0, 30.0, 8.0], 0.0, true));
    }

    #[test]
    fn pieces_appear_by_and_by_in_front_of_the_effect_and_end_their_way() {
        let gather = EffectGather {
            count: 5,
            arrivals: Some(2),
            angles: Some([[-90.0, 90.0]; 2]),
            distances: [100.0, 100.0],
            speed: 30.0,
            steady_size: Some(0.5),
            ..GATHER
        };
        let chance = &mut Rng::with_seed(4);
        let mut comers = Gather::new(&gather, chance);
        let mut counts = vec![comers.comers.len()];
        for tick in 0..8 {
            comers.advance(&gather, tick < 3, chance);
            counts.push(comers.comers.len());
        }
        // The first ones are there after four ticks.
        assert_eq!(counts, [2, 4, 5, 5, 3, 1, 0, 0, 0]);
        assert!(comers.is_over());
        let comers = Gather::new(&gather, chance);
        let scene = ScatterScene {
            turn: Quat::from_rotation_y(std::f32::consts::PI),
            ..scene()
        };
        for sight in comers.sights(&gather, &scene) {
            assert!(sight.placement.translation.z <= 1e-3, "{sight:?}");
            assert_eq!(
                Mat3::from(sight.placement.matrix3),
                Mat3::from_diagonal(Vec3::splat(0.5))
            );
        }
    }
}
