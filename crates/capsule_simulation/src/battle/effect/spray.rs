use capsule_content::definition::effect::EffectSpray;
use fastrand::Rng;
use glam::{Affine3A, Mat3, Quat, Vec3};

use super::EffectSight;
use super::particle::Particle;
use super::scattered::ScatterScene;
use super::turn::turned;

/// The pieces an effect throws around, once they are thrown.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Spray {
    is_thrown: bool,
    particles: Vec<Particle>,
}

impl Spray {
    /// Goes on for one tick, `age` being the one of the effect.
    pub(super) fn advance(&mut self, spray: &EffectSpray, age: f32, chance: &mut Rng) {
        self.particles.retain_mut(|particle| particle.advance(spray));
        if !self.is_thrown && age >= spray.delay as f32 {
            self.is_thrown = true;
            self.particles = if spray.thrown.is_empty() {
                let [least, most] = spray.count;
                let count = chance.u32(least..=most.max(least));
                (0..count).map(|_| Particle::new(spray, chance)).collect()
            } else {
                let thrown = spray.thrown.iter();
                thrown
                    .map(|&thrown| Particle::thrown(spray, thrown, chance))
                    .collect()
            };
        }
    }

    /// Ends the pieces that have met the floor of the stage, `centre` and `turn` being those of the effect and `floor`
    /// giving the height of the floor at a place, seen from a height.
    pub(super) fn land(
        &mut self,
        spray: &EffectSpray,
        (centre, turn, size): (Vec3, Quat, f32),
        floor: &impl Fn(Vec3, f32) -> f32,
    ) {
        let Some(step) = spray.floor_step else {
            return;
        };
        self.particles.retain(|particle| {
            let place = centre + particle.place(turn, [particle.distance, particle.fallen]) * size;
            place.y > floor(place, place.y + step)
        });
    }

    /// Whether nothing more will be seen of it.
    pub(super) const fn is_over(&self) -> bool {
        self.is_thrown && self.particles.is_empty()
    }

    /// Its pieces.
    pub(super) fn sights<'a>(
        &'a self,
        spray: &'a EffectSpray,
        scene: &'a ScatterScene,
    ) -> impl Iterator<Item = EffectSight> + 'a {
        let team = if spray.is_by_team {
            scene.team_frame as usize
        } else {
            0
        };
        self.particles.iter().map(move |particle| {
            let distance = scene.between(particle.previous_distance, particle.distance);
            let fallen = scene.between(particle.previous_fallen, particle.fallen);
            let place = scene.centre + particle.place(scene.turn, [distance, fallen]) * scene.size;
            let mut stretch = Vec3::ONE;
            let axes = match spray.trail {
                Some(trail) => {
                    let reach = trail.reach * particle.limit;
                    stretch.x = (particle.length * (reach - distance) / reach).max(1.0);
                    scene.along(particle.way, place)
                }
                None => {
                    let turn = turned(particle.angles + particle.spin * (scene.share - 1.0));
                    Mat3::from_quat(if particle.is_aligned {
                        scene.turn * turn
                    } else {
                        turn
                    })
                }
            };
            let axes = axes * Mat3::from_diagonal(stretch * particle.size * scene.size);
            EffectSight {
                piece: particle.piece + team,
                frame: spray.frame,
                opacity: scene.between(particle.previous_opacity, particle.opacity),
                placement: Affine3A::from_mat3_translation(axes, place),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use capsule_content::definition::effect::{SprayTrail, ThrownPiece};
    use glam::Quat;

    use super::*;
    use crate::battle::effect::Viewer;

    fn scene() -> ScatterScene {
        ScatterScene {
            centre: Vec3::X,
            turn: Quat::IDENTITY,
            size: 2.0,
            team_frame: 1.0,
            viewer: Viewer {
                eye: Vec3::new(1.0, 500.0, 0.0),
                height: Vec3::Z,
            },
            share: 1.0,
        }
    }

    fn definition() -> EffectSpray {
        EffectSpray {
            piece: 2,
            is_by_team: true,
            delay: 1,
            count: [3, 3],
            speeds: [10.0, 10.0],
            distances: [100.0, 100.0],
            sizes: [1.5, 1.5],
            ticks: Some(2),
            ..EffectSpray::default()
        }
    }

    #[test]
    fn the_pieces_leave_together_after_their_delay() {
        let (definition, scene) = (definition(), scene());
        let mut chance = Rng::with_seed(1);
        let mut spray = Spray::default();
        spray.advance(&definition, 0.0, &mut chance);
        assert_eq!(spray.sights(&definition, &scene).count(), 0);
        assert!(!spray.is_over());
        spray.advance(&definition, 1.0, &mut chance);
        spray.advance(&definition, 2.0, &mut chance);
        let sights: Vec<_> = spray.sights(&definition, &scene).collect();
        assert_eq!(sights.len(), 3);
        assert_eq!(sights[0].piece, 3);
        assert_eq!(sights[0].placement.translation, Vec3::new(1.0, 0.0, 20.0).into());
        assert_eq!(sights[0].placement.matrix3.x_axis, (Vec3::X * 3.0).into());
        spray.advance(&definition, 3.0, &mut chance);
        assert!(spray.is_over());
    }

    #[test]
    fn the_floor_of_the_stage_ends_the_pieces_that_can_meet_it() {
        let definition = EffectSpray {
            delay: 0,
            fall: 10.0,
            floor_step: Some(5.0),
            ticks: None,
            ..definition()
        };
        let mut chance = Rng::with_seed(1);
        let mut spray = Spray::default();
        let floor = |_: Vec3, top: f32| if top >= -6.0 { -6.0 } else { -50.0 };
        let mut land = |spray: &mut Spray, age| {
            spray.advance(&definition, age, &mut chance);
            spray.land(&definition, (Vec3::ZERO, Quat::IDENTITY, 1.0), &floor);
            spray.is_over()
        };
        assert!(!land(&mut spray, 0.0) && !land(&mut spray, 1.0));
        assert!(land(&mut spray, 2.0));
    }

    #[test]
    fn a_piece_with_a_place_of_its_own_leaves_it_away_from_the_centre() {
        let definition = EffectSpray {
            thrown: vec![ThrownPiece {
                piece: 7,
                place: [0.0, 0.0, 50.0],
            }],
            is_by_team: false,
            delay: 0,
            speeds: [10.0, 10.0],
            gain: 0.0,
            ticks: Some(3),
            fades_from: Some(1),
            ..definition()
        };
        let mut chance = Rng::with_seed(1);
        let mut spray = Spray::default();
        spray.advance(&definition, 0.0, &mut chance);
        let scene = ScatterScene {
            turn: Quat::from_rotation_y(FRAC_PI_2),
            ..scene()
        };
        let seen = |spray: &Spray| {
            let sights: Vec<_> = spray.sights(&definition, &scene).collect();
            let [sight] = sights.as_slice() else {
                panic!("one piece: {sights:?}");
            };
            (
                sight.piece,
                Vec3::from(sight.placement.translation),
                sight.opacity,
            )
        };
        let (piece, place, opacity) = seen(&spray);
        assert_eq!((piece, opacity), (7, 1.0));
        assert!(place.abs_diff_eq(Vec3::new(101.0, 0.0, 0.0), 1e-3), "{place}");
        spray.advance(&definition, 1.0, &mut chance);
        spray.advance(&definition, 2.0, &mut chance);
        let (_, place, opacity) = seen(&spray);
        assert!(place.abs_diff_eq(Vec3::new(101.0, 0.0, 40.0), 1e-3), "{place}");
        assert_eq!(opacity, 0.5);
        spray.advance(&definition, 3.0, &mut chance);
        assert!(spray.is_over());
    }

    #[test]
    fn a_trail_goes_along_the_way_and_faces_the_camera() {
        let definition = EffectSpray {
            delay: 0,
            trail: Some(SprayTrail {
                lengths: [4.0, 4.0],
                reach: 2.0,
            }),
            ..definition()
        };
        let mut chance = Rng::with_seed(1);
        let mut spray = Spray::default();
        spray.advance(&definition, 0.0, &mut chance);
        let scene = scene();
        let sight = spray.sights(&definition, &scene).next().unwrap();
        let axes = sight.placement.matrix3;
        assert!(axes.x_axis.abs_diff_eq((Vec3::Z * 12.0).into(), 1e-3), "{axes}");
        assert!(axes.z_axis.abs_diff_eq((Vec3::Y * 3.0).into(), 1e-3), "{axes}");
    }
}
