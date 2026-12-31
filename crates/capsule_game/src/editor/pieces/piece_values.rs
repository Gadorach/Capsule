use capsule_content::definition::PieceRetouch;
use capsule_content::definition::contents::AddedPiece;
use capsule_model::skeleton::Joint;
use capsule_modelling::transform::TransformStep;
use glam::{Affine3A, Quat, Vec3};

use crate::screen::LayerSpace;

/// Least size of a piece along an axis, a thing without any size never coming back from it.
const LEAST_SIZE: f32 = 1.0e-3;

/// Parts of a unit that are kept of the places, the angles and the sizes that are counted.
const PRECISION: f32 = 1.0e4;

/// What the player changes in the way a piece is shown.
///
/// Those of a piece that the script shows are added to what the script does, so that it still moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PieceValues {
    /// Its place in its layer.
    pub place: Vec3,
    /// How it is turned around the axes of its layer, in degrees.
    pub turn: Vec3,
    /// Its size along each of its own axes.
    pub size: Vec3,
    /// What its colours are multiplied by.
    pub colour: [f32; 3],
    /// What its opacity is multiplied by.
    pub opacity: f32,
    /// Whether it is drawn.
    pub is_visible: bool,
}

impl PieceValues {
    /// Those of a piece that the script shows and in which nothing changes.
    pub const NONE: Self = Self {
        place: Vec3::ZERO,
        turn: Vec3::ZERO,
        size: Vec3::ONE,
        colour: [1.0; 3],
        opacity: 1.0,
        is_visible: true,
    };

    /// Those of a piece that the script shows.
    pub fn of_retouch(retouch: &PieceRetouch) -> Self {
        Self {
            place: retouch.shift.into(),
            turn: retouch.turn.into(),
            size: Vec3::from(retouch.stretch) * retouch.size,
            colour: retouch.colour,
            opacity: retouch.opacity,
            is_visible: !retouch.is_hidden,
        }
    }

    /// What changes in a piece that the script shows.
    pub fn retouch(&self) -> PieceRetouch {
        let is_even = self.size == Vec3::splat(self.size.x);
        PieceRetouch {
            shift: self.place.into(),
            size: if is_even { self.size.x } else { 1.0 },
            stretch: if is_even {
                PieceRetouch::NONE.stretch
            } else {
                self.size.into()
            },
            turn: self.turn.into(),
            colour: self.colour,
            opacity: self.opacity,
            is_hidden: !self.is_visible,
        }
    }

    /// Those of a piece of the contents, `root` being where its first joint is in its layer.
    pub fn of_added(piece: &AddedPiece, root: &Affine3A) -> Self {
        let (size, turn, place) = root.to_scale_rotation_translation();
        let is_along = piece.follows.is_some();
        let place = if is_along { Vec3::ZERO } else { rounded(place) };
        Self {
            place: piece.place.map_or(place, Vec3::from),
            turn: piece.turn.map_or_else(|| rounded(degrees(turn)), Vec3::from),
            size: piece.size.map_or_else(|| rounded(size), Vec3::from),
            colour: piece.colour,
            opacity: piece.opacity,
            is_visible: !piece.is_hidden,
        }
    }

    /// Changes a piece of the contents, which keeps what is not told of it when it is as `before`.
    pub fn write(&self, before: &Self, piece: &mut AddedPiece) {
        let changed = |value: Vec3, before: Vec3| (value != before).then(|| value.to_array());
        piece.place = changed(self.place, before.place).or(piece.place);
        piece.turn = changed(self.turn, before.turn).or(piece.turn);
        piece.size = changed(self.size, before.size).or(piece.size);
        piece.colour = self.colour;
        piece.opacity = self.opacity;
        piece.is_hidden = !self.is_visible;
    }

    /// Those of the piece once it has moved, turned or changed size in the world its layer has a space in.
    #[must_use]
    pub fn moved(&self, step: &TransformStep, space: &LayerSpace) -> Self {
        let mut moved = *self;
        moved.place = rounded(self.place + space.way_back(step.translation));
        if step.rotation != Quat::IDENTITY {
            let axes = space.rotation();
            let turn = axes.inverse() * step.rotation * axes;
            moved.turn = rounded(degrees(turn * rotation(self.turn)));
        }
        let size = self.size * step.scale;
        moved.size = Vec3::select(
            size.abs().cmplt(Vec3::splat(LEAST_SIZE)),
            self.size,
            rounded(size),
        );
        moved
    }
}

/// The nearest values that are short to write, without any negative zero.
pub(super) fn rounded(values: Vec3) -> Vec3 {
    (values * PRECISION).round() / PRECISION + Vec3::ZERO
}

/// The turn of some angles in degrees.
fn rotation(angles: Vec3) -> Quat {
    Joint::rotation(angles.map(f32::to_radians))
}

fn degrees(turn: Quat) -> Vec3 {
    Joint::angles(turn).map(f32::to_degrees)
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::common::LocalisedText;
    use capsule_content::definition::contents::{LayerPlace, ShownThing};
    use capsule_model::scene::ScreenPart;

    use super::*;

    fn flat() -> LayerSpace {
        LayerSpace::new([None, None], [ScreenPart::WHOLE; 2], None)
    }

    #[test]
    fn a_retouch_is_the_same_once_it_has_been_shown() {
        let even = PieceRetouch {
            shift: [1.0, 2.0, 3.0],
            size: 1.5,
            is_hidden: true,
            ..PieceRetouch::NONE
        };
        let uneven = PieceRetouch {
            size: 2.0,
            stretch: [1.0, 2.0, 1.0],
            turn: [0.0, 0.0, 30.0],
            ..PieceRetouch::NONE
        };
        assert_eq!(PieceValues::of_retouch(&even).retouch(), even);
        assert_eq!(PieceValues::NONE.retouch(), PieceRetouch::NONE);
        let written = PieceValues::of_retouch(&uneven).retouch();
        assert_eq!((written.size, written.stretch), (1.0, [2.0, 4.0, 2.0]));
        assert_eq!(written.turn, uneven.turn);
    }

    #[test]
    fn a_piece_only_tells_what_has_changed() {
        let words = ShownThing::Text {
            style: "titles".parse().expect("a name"),
            words: LocalisedText::default(),
        };
        let mut piece = AddedPiece::new(LayerPlace::OfScript(0), words);
        let root = Affine3A::from_translation(Vec3::new(4.0, 5.0, 6.0));
        let before = PieceValues::of_added(&piece, &root);
        assert_eq!(before.place, Vec3::new(4.0, 5.0, 6.0));
        let after = PieceValues {
            place: Vec3::X,
            ..before
        };
        after.write(&before, &mut piece);
        assert_eq!(
            (piece.place, piece.turn, piece.size),
            (Some([1.0, 0.0, 0.0]), None, None)
        );
        assert_eq!(PieceValues::of_added(&piece, &root).place, Vec3::X);
        (piece.place, piece.follows) = (None, Some("gear".to_owned()));
        assert_eq!(PieceValues::of_added(&piece, &root).place, Vec3::ZERO);
    }

    #[test]
    fn a_piece_moves_in_its_layer_as_in_the_world() {
        let values = PieceValues::NONE;
        let step = TransformStep {
            translation: Vec3::new(-14.0, 3.0, 0.0),
            rotation: Quat::from_rotation_z(0.5),
            scale: Vec3::new(2.0, 1.0, 0.0),
            ..TransformStep::default()
        };
        let moved = values.moved(&step, &flat());
        // The units of a flat layer are narrower than those of the world.
        assert!((moved.place.x + 15.0).abs() < 1e-3, "{}", moved.place);
        assert!((moved.place.y - 3.0).abs() < 1e-4);
        assert!(
            (moved.turn.z - 0.5_f32.to_degrees()).abs() < 1e-3,
            "{}",
            moved.turn
        );
        assert_eq!(moved.size, Vec3::new(2.0, 1.0, 1.0));
        assert_eq!(values.moved(&TransformStep::default(), &flat()), values);
    }
}
