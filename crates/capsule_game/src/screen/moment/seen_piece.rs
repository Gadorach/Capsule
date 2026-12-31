use glam::{Vec2, Vec3};

use super::PieceGrip;
use crate::screen::changes::ScreenPiece;

/// A piece where the player sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenPiece {
    /// Which one it is.
    pub piece: ScreenPiece,
    /// Its triangles, in shares of the width and of the height of the picture from its upper left corner.
    pub triangles: Vec<[Vec2; 3]>,
    /// What its place changes by when it goes across the whole picture, then down the whole picture.
    pub strides: [Vec3; 2],
    /// Where the mouse takes it, unless its place is behind the camera.
    pub grip: Option<PieceGrip>,
}

impl SeenPiece {
    /// The upper left and the lower right corners of what it covers.
    pub fn corners(&self) -> [Vec2; 2] {
        let places = self.triangles.iter().flatten();
        places.fold([Vec2::INFINITY, Vec2::NEG_INFINITY], |[first, last], place| {
            [first.min(*place), last.max(*place)]
        })
    }

    /// The share of the picture that is between its corners.
    pub fn extent(&self) -> f32 {
        let [first, last] = self.corners();
        (last - first).max(Vec2::ZERO).element_product()
    }

    /// Whether one of its triangles is at a place of the picture.
    pub fn covers(&self, place: Vec2) -> bool {
        self.triangles.iter().any(|corners| is_inside(corners, place))
    }

    /// What its place changes by when it goes by some shares of the width and of the height of the picture.
    pub fn stride(&self, shares: Vec2) -> Vec3 {
        let [across, down] = self.strides;
        across * shares.x + down * shares.y
    }
}

/// Whether a place is in a triangle, whichever way it turns.
fn is_inside([first, second, third]: &[Vec2; 3], place: Vec2) -> bool {
    let sides = [(first, second), (second, third), (third, first)];
    let sides = sides.map(|(from, to)| (to - from).perp_dot(place - from));
    sides.iter().all(|side| *side >= 0.0) || sides.iter().all(|side| *side <= 0.0)
}

#[cfg(test)]
mod tests {
    use capsule_content::asset::AssetReference;

    use super::*;
    use crate::screen::changes::PieceName;

    #[test]
    fn a_piece_covers_the_places_of_its_triangles_only() {
        let file = AssetReference::whole("title.arc".to_owned().try_into().expect("a name"));
        let piece = SeenPiece {
            piece: PieceName::new(&file, 2).into(),
            triangles: vec![[
                Vec2::new(0.25, 0.25),
                Vec2::new(0.75, 0.25),
                Vec2::new(0.25, 0.75),
            ]],
            strides: [Vec3::X * 640.0, Vec3::Y * -480.0],
            grip: None,
        };
        assert!(piece.covers(Vec2::new(0.3, 0.3)));
        assert!(!piece.covers(Vec2::new(0.7, 0.7)));
        assert_eq!(piece.corners(), [Vec2::splat(0.25), Vec2::splat(0.75)]);
        assert_eq!(piece.extent(), 0.25);
        assert_eq!(piece.stride(Vec2::new(0.5, 0.25)), Vec3::new(320.0, -120.0, 0.0));
    }
}
