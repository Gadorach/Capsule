use std::collections::BTreeMap;

use capsule_model::scene::PieceAnimation;
use capsule_model::skeleton::HeldPart;

use super::{MovingPart, UnitPose};

/// How far a part of a unit is in the movement its model keeps for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartSurface {
    /// The part.
    pub held: HeldPart,
    /// Frame it was at before the tick.
    start: f32,
    /// Frames it goes on by in the tick.
    pace: f32,
}

impl PartSurface {
    /// The parts of a unit after a tick, `before` being those of a tick before and `movements` those its model keeps.
    #[must_use]
    pub fn all_after(
        before: &[Self],
        pose: &UnitPose,
        movements: &BTreeMap<usize, PieceAnimation>,
    ) -> Vec<Self> {
        let moving = pose.moving_parts.iter();
        moving
            .filter_map(|&moving| Some(Self::after(before, moving, movements.get(&moving.held.part)?)))
            .collect()
    }

    /// The part after a tick, `before` being the ones of the unit a tick before.
    fn after(before: &[Self], moving: MovingPart, movement: &PieceAnimation) -> Self {
        let mut before = before.iter();
        let before = before.find(|before| before.held == moving.held);
        Self {
            held: moving.held,
            start: moving
                .frame
                .or_else(|| before.map(|before| before.frame(movement)))
                .unwrap_or_default(),
            pace: moving.pace,
        }
    }

    /// The part when only a share of its tick, from 0 to 1, has passed.
    #[must_use]
    pub fn at(self, share: f32) -> Self {
        Self {
            pace: self.pace * share,
            ..self
        }
    }

    /// The frame it is at.
    #[must_use]
    pub fn frame(&self, movement: &PieceAnimation) -> f32 {
        movement.advanced(self.start, self.pace)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_goes_on_from_where_it_was() {
        let movement = PieceAnimation {
            length: 10.0,
            ..PieceAnimation::default()
        };
        let moving = |copy| MovingPart {
            held: HeldPart { part: 1, copy },
            frame: None,
            pace: 6.0,
        };
        let first = PartSurface::after(&[], moving(0), &movement);
        assert_eq!(first.frame(&movement), 6.0);
        let second = PartSurface::after(&[first], moving(0), &movement);
        assert_eq!(second.frame(&movement), 2.0);
        assert_eq!(second.at(0.5).frame(&movement), 9.0);
        let other = PartSurface::after(&[first], moving(1), &movement);
        assert_eq!(other.frame(&movement), 6.0);
        let taken = MovingPart {
            frame: Some(1.0),
            pace: 0.0,
            ..moving(0)
        };
        assert_eq!(
            PartSurface::after(&[first], taken, &movement).frame(&movement),
            1.0
        );
    }
}
