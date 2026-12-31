use capsule_content::definition::common::numbers_at;
use capsule_content::definition::effect::EffectWhirl;
use fastrand::Rng;
use glam::{Affine3A, Quat, Vec3};

use super::EffectSight;
use super::chance::between;
use super::scattered::ScatterScene;

/// Limits of the angles a piece starts at, in degrees.
const ANY_WAY: [f32; 2] = [0.0, 360.0];

/// The pieces that whirl around an effect.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Whirl {
    turners: Vec<Turner>,
}

/// A piece that whirls around an effect.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Turner {
    /// Where it has started from the axis of the effect.
    start: Vec3,
    /// How it was turned around Y then, in degrees.
    facing: f32,
    ticks: u32,
    /// How far it has gone around the axis, in degrees.
    turned: f32,
    /// How far it had gone before the last tick, in degrees.
    turned_before: f32,
}

impl Turner {
    fn new(whirl: &EffectWhirl, chance: &mut Rng) -> Self {
        let way = Quat::from_rotation_y(between(ANY_WAY, chance).to_radians());
        let distance = between(whirl.distances, chance);
        let height = between(whirl.heights, chance);
        Self {
            start: way * Vec3::new(0.0, height, distance),
            facing: between(ANY_WAY, chance),
            ticks: 0,
            turned: 0.0,
            turned_before: 0.0,
        }
    }
}

impl Whirl {
    /// The pieces of an effect that has just appeared.
    pub(super) fn new(whirl: &EffectWhirl, chance: &mut Rng) -> Self {
        let turners = (0..whirl.count).map(|_| Turner::new(whirl, chance));
        Self {
            turners: turners.collect(),
        }
    }

    /// Goes on for one tick, `made_turn` being what is added to their turn if something still makes the effect.
    pub(super) fn advance(&mut self, whirl: &EffectWhirl, made_turn: Option<f32>, chance: &mut Rng) {
        let turn = whirl.turn + made_turn.unwrap_or_default();
        self.turners.retain_mut(|turner| {
            turner.ticks += 1;
            turner.turned_before = turner.turned;
            turner.turned += turn;
            turner.ticks < whirl.ticks
        });
        if made_turn.is_some() {
            let missing = whirl.count.saturating_sub(self.turners.len());
            self.turners
                .extend((0..missing).map(|_| Turner::new(whirl, chance)));
        }
    }

    /// Whether none of its pieces is left.
    pub(super) const fn is_over(&self) -> bool {
        self.turners.is_empty()
    }

    /// Its pieces.
    pub(super) fn sights<'a>(
        &'a self,
        whirl: &'a EffectWhirl,
        scene: &'a ScatterScene,
    ) -> impl Iterator<Item = EffectSight> + 'a {
        self.turners.iter().map(move |turner| {
            let age = scene.between(turner.ticks.saturating_sub(1) as f32, turner.ticks as f32);
            let [_, x, y, z] = numbers_at(&whirl.sizes, age).unwrap_or([1.0; 4]);
            let turned = scene.between(turner.turned_before, turner.turned);
            let turned = |start: f32| Quat::from_rotation_y((start + turned).to_radians());
            EffectSight {
                piece: whirl.piece,
                frame: whirl.frame.unwrap_or(scene.team_frame),
                opacity: 1.0,
                placement: Affine3A::from_scale_rotation_translation(
                    Vec3::new(x, y, z) * scene.size,
                    scene.turn * turned(turner.facing),
                    scene.centre + scene.turn * turned(0.0) * turner.start * scene.size,
                ),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battle::effect::Viewer;

    #[test]
    fn pieces_whirl_around_the_axis_until_nothing_makes_them() {
        let whirl = EffectWhirl {
            piece: 9,
            count: 3,
            ticks: 4,
            distances: [20.0, 40.0],
            heights: [5.0, 6.0],
            turn: 30.0,
            made_turn: 60.0,
            sizes: vec![[0.0, 0.5, 0.5, 0.5], [4.0, 1.0, 1.0, 1.0]],
            ..EffectWhirl::default()
        };
        let chance = &mut Rng::with_seed(7);
        let mut pieces = Whirl::new(&whirl, chance);
        let scene = ScatterScene {
            centre: Vec3::Y * 100.0,
            turn: Quat::IDENTITY,
            size: 2.0,
            team_frame: 1.0,
            viewer: Viewer {
                eye: Vec3::Z,
                height: Vec3::Y,
            },
            share: 1.0,
        };
        let first = |pieces: &Whirl| pieces.sights(&whirl, &scene).next().unwrap().placement;
        let before = first(&pieces);
        pieces.advance(&whirl, Some(whirl.made_turn), chance);
        let after = first(&pieces);
        let place = Vec3::from(before.translation) - scene.centre;
        assert!((40.0..=80.0).contains(&place.with_y(0.0).length()) && (10.0..=12.0).contains(&place.y));
        let quarter = Quat::from_rotation_y(90.0_f32.to_radians()) * place + scene.centre;
        assert!(Vec3::from(after.translation).abs_diff_eq(quarter, 1e-3));
        assert!((after.matrix3.x_axis.length() - 1.25).abs() < 1e-4);
        for _ in 0..8 {
            pieces.advance(&whirl, Some(whirl.made_turn), chance);
            assert_eq!(pieces.turners.len(), 3);
        }
        let turned = pieces.turners.last().unwrap().turned;
        pieces.advance(&whirl, None, chance);
        assert_eq!(pieces.turners.last().unwrap().turned, turned + whirl.turn);
        for _ in 0..3 {
            pieces.advance(&whirl, None, chance);
        }
        assert!(pieces.is_over());
    }
}
