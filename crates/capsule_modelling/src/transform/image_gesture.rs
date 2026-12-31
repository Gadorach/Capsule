use glam::Vec2;

use super::{GestureKind, NumberEntry};
use crate::operation::dressing::MoveImage;

/// Nearest the mouse starts from the pivot, as a share of the image, so that a size does not change too fast.
const NEAREST: f32 = 0.02;

/// A move, a turn or a change of size that is being done on the image.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageGesture {
    /// What it does.
    pub kind: GestureKind,
    /// The only axis it changes, if there is one: 0 for the width, 1 for the height.
    pub axis: Option<usize>,
    /// The number that has been typed.
    pub number: NumberEntry,
    pivot: Vec2,
    start: Vec2,
}

impl ImageGesture {
    /// Starts a gesture around a place of the image, where the mouse is.
    #[must_use]
    pub fn new(kind: GestureKind, pivot: Vec2, mouse: Vec2) -> Self {
        Self {
            kind,
            axis: None,
            number: NumberEntry::default(),
            pivot,
            start: mouse,
        }
    }

    /// Keeps the gesture to an axis, or leaves it free when it already was so.
    pub fn constrain(&mut self, axis: usize) {
        self.axis = (self.axis != Some(axis)).then_some(axis);
    }

    /// What it has done once the mouse is somewhere on the image.
    #[must_use]
    pub fn moved(&self, mouse: Vec2) -> MoveImage {
        let still = MoveImage {
            pivot: self.pivot,
            ..MoveImage::default()
        };
        let only = |value: Vec2, rest: f32| {
            let axis = |axis: usize| {
                if self.axis.is_none_or(|own| own == axis) {
                    value[axis]
                } else {
                    rest
                }
            };
            Vec2::new(axis(0), axis(1))
        };
        let number = self.number.value();
        let [start, now] = [self.start, mouse].map(|mouse| mouse - self.pivot);
        match self.kind {
            GestureKind::Move => {
                // A number goes along the width unless the player has chosen the height.
                let typed =
                    number.map(|number| if self.axis == Some(1) { Vec2::Y } else { Vec2::X } * number);
                MoveImage {
                    step: only(typed.unwrap_or(now - start), 0.0),
                    ..still
                }
            }
            GestureKind::Turn => MoveImage {
                turn: number.map_or_else(|| start.angle_to(now), f32::to_radians),
                ..still
            },
            GestureKind::Scale => {
                let size = number.unwrap_or_else(|| now.length() / start.length().max(NEAREST));
                MoveImage {
                    scale: only(Vec2::splat(size), 1.0),
                    ..still
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    #[test]
    fn the_mouse_moves_turns_and_resizes() {
        let gesture = |kind| ImageGesture::new(kind, Vec2::splat(0.5), Vec2::new(1.0, 0.5));
        let mut moved = gesture(GestureKind::Move);
        assert_eq!(moved.moved(Vec2::new(1.25, 1.0)).step, Vec2::new(0.25, 0.5));
        moved.constrain(1);
        assert_eq!(moved.moved(Vec2::new(1.25, 1.0)).step, Vec2::new(0.0, 0.5));
        moved.number.write('2');
        assert_eq!(moved.moved(Vec2::ZERO).step, Vec2::Y * 2.0);
        let turned = gesture(GestureKind::Turn).moved(Vec2::new(0.5, 1.0));
        assert!((turned.turn - FRAC_PI_2).abs() < 1e-5);
        let mut sized = gesture(GestureKind::Scale);
        assert_eq!(sized.moved(Vec2::new(1.5, 0.5)).scale, Vec2::splat(2.0));
        sized.constrain(0);
        assert_eq!(sized.moved(Vec2::new(1.5, 0.5)).scale, Vec2::new(2.0, 1.0));
    }
}
