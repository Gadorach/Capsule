use capsule_content::definition::borg::combat::ProjectilePiece;

use super::Projectile;
use super::shown_piece::{PieceSetting, ShownPiece};
use crate::unit::UnitId;

/// Share of a piece under which nothing is seen of it any more.
const FAINTEST: f32 = 0.01;

/// A piece of a projectile that is still seen once it is over, smaller and fainter at each tick.
#[derive(Debug, Clone, PartialEq)]
pub struct Afterglow {
    /// The unit that shot the projectile.
    pub owner: UnitId,
    /// Team of that unit.
    pub team: usize,
    piece: ProjectilePiece,
    setting: PieceSetting,
    /// What is left of its size and of its opacity from a tick to the next one.
    fading: f32,
    /// What is left of them now.
    strength: f32,
    previous_strength: f32,
}

impl Afterglow {
    /// What a piece leaves when it is over, if it leaves anything.
    pub(super) fn of(
        projectile: &Projectile,
        piece: &ProjectilePiece,
        setting: PieceSetting,
    ) -> Option<Self> {
        Some(Self {
            owner: projectile.owner,
            team: projectile.team(),
            fading: piece.afterglow?,
            piece: piece.clone(),
            setting,
            strength: 1.0,
            previous_strength: 1.0,
        })
    }

    /// Fades for one tick, and tells whether something is still seen of it.
    pub(in crate::battle) fn fade(&mut self) -> bool {
        self.settle();
        self.strength *= self.fading;
        self.setting.age += 1.0;
        self.setting.spun += 1.0;
        self.strength >= FAINTEST
    }

    /// Forgets how it was before it faded last.
    pub(in crate::battle) const fn settle(&mut self) {
        self.previous_strength = self.strength;
    }

    /// What is seen of it, `share` of a tick after the previous one.
    pub fn pieces(&self, share: f32) -> impl Iterator<Item = ShownPiece<'_>> {
        let strength = self.previous_strength + (self.strength - self.previous_strength) * share;
        let ahead = share - 1.0;
        let setting = PieceSetting {
            stretch: self.setting.stretch * strength,
            opacity: self.setting.opacity * strength,
            age: (self.setting.age + ahead).max(0.0),
            spun: self.setting.spun + ahead,
            ..self.setting
        };
        setting.show(&self.piece)
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Quat, Vec3};

    use super::*;

    fn glow(fading: f32) -> Afterglow {
        Afterglow {
            owner: UnitId(0),
            team: 0,
            piece: ProjectilePiece::still(None, 1),
            setting: PieceSetting {
                placement: Affine3A::from_translation(Vec3::X),
                growth: 1.0,
                stretch: Vec3::ONE,
                opacity: 0.5,
                age: 1.0,
                spun: 1.0,
                reach: None,
                seed: 0,
                turn: Quat::IDENTITY,
                moment: None,
            },
            fading,
            strength: 1.0,
            previous_strength: 1.0,
        }
    }

    #[test]
    fn it_is_smaller_and_fainter_until_nothing_is_left_of_it() {
        let mut glow = glow(0.5);
        assert!(glow.fade());
        let shown: Vec<_> = glow.pieces(1.0).collect();
        let width = shown[0].placement.matrix3.x_axis.length();
        assert_eq!((shown.len(), width, shown[0].opacity), (1, 0.5, 0.25));
        assert_eq!(shown[0].placement.translation, Vec3::X.into());
        assert_eq!(glow.pieces(0.0).next().expect("a piece").opacity, 0.5);
        // The seventh half of it is under one hundredth.
        assert_eq!((0..10).take_while(|_| glow.fade()).count(), 5);
    }

    #[test]
    fn it_stays_as_it_is_while_its_unit_is_still() {
        let mut glow = glow(0.5);
        glow.fade();
        glow.settle();
        let opacity = |share| glow.pieces(share).next().expect("a piece").opacity;
        assert_eq!((opacity(0.0), opacity(1.0)), (0.25, 0.25));
    }
}
