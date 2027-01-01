use capsule_content::definition::effect::EffectPiece;
use fastrand::Rng;
use glam::Vec3;

use super::turn::{any_angles, shared_turn};
use crate::luck::Draw;

/// What chance has chosen for a copy of a piece of an effect: which piece it is, and how it is turned in degrees around
/// each axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PieceTurns {
    /// Position of the piece in the scene, or nothing for the usual one.
    chosen: Option<usize>,
    /// How it is turned.
    any: Vec3,
    /// How much it turns in each tick.
    spin: Vec3,
}

impl PieceTurns {
    /// The turns of a piece that has just appeared.
    pub(super) fn new(piece: &EffectPiece, chance: &mut Rng) -> Self {
        let shared = piece.shared_spin.map(|spin| shared_turn(spin, chance));
        Self {
            chosen: chance.pick(&piece.choices).copied(),
            any: any_angles(piece.any_turn, chance),
            spin: Vec3::from(piece.spin) + shared.unwrap_or(Vec3::ZERO),
        }
    }

    /// Lets chance choose again how the piece is turned.
    pub(super) fn draw(&mut self, piece: &EffectPiece, chance: &mut Rng) {
        self.any = any_angles(piece.any_turn, chance);
    }

    /// Position of the piece in the scene, when chance has chosen it.
    pub(super) const fn chosen(self) -> Option<usize> {
        self.chosen
    }

    /// How the piece is turned some ticks after it has appeared.
    pub(super) fn at(self, ticks: f32) -> Vec3 {
        self.any + self.spin * ticks
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::effect::SharedSpin;

    use super::*;

    #[test]
    fn chance_chooses_a_copy_once() {
        let piece = EffectPiece {
            choices: vec![4, 7],
            ..EffectPiece::default()
        };
        let mut chance = Rng::with_seed(3);
        let chosen: Vec<_> = (0..20)
            .filter_map(|_| PieceTurns::new(&piece, &mut chance).chosen())
            .collect();
        assert_eq!(chosen.len(), 20);
        assert!(chosen.contains(&4) && chosen.contains(&7));
        assert_eq!(
            PieceTurns::new(&EffectPiece::default(), &mut chance).chosen(),
            None
        );
    }

    #[test]
    fn chance_adds_to_the_turn_of_each_tick() {
        let piece = EffectPiece {
            spin: [0.0, 5.0, 0.0],
            shared_spin: Some(SharedSpin {
                turn: 8.0,
                axes: [0, 2],
            }),
            ..EffectPiece::default()
        };
        let turned = PieceTurns::new(&piece, &mut Rng::with_seed(5)).at(2.0);
        assert!((turned.x.abs() + turned.z.abs() - 16.0).abs() < 1e-4, "{turned}");
        assert_eq!(turned.y, 10.0);
    }

    #[test]
    fn a_piece_can_be_turned_anew() {
        let piece = EffectPiece {
            any_turn: [true, false, false],
            ..EffectPiece::default()
        };
        let chance = &mut Rng::with_seed(5);
        let mut turns = PieceTurns::new(&piece, chance);
        let before = turns.at(0.0);
        turns.draw(&piece, chance);
        assert_ne!(before, turns.at(0.0));
    }
}
