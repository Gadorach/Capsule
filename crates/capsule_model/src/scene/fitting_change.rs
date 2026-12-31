use glam::Vec2;

/// What a fitting does to the places of something on the picture, whose middle is at 0 and whose sides are at -1 and 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FittingChange {
    /// What the places are multiplied by.
    pub scale: Vec2,
    /// What is then added to them.
    pub shift: Vec2,
    /// What goes with the sides, if anything does.
    pub sides: Option<SideChange>,
}

impl FittingChange {
    /// Where a place of the picture goes.
    #[must_use]
    pub fn apply(&self, place: Vec2) -> Vec2 {
        let fitted = place * self.scale + self.shift;
        let Some(sides) = &self.sides else {
            return fitted;
        };
        let low = place - sides.room;
        let low = Vec2::select(place.cmple(-sides.edge), low.min(Vec2::NEG_ONE), low);
        let high = place + sides.room;
        let high = Vec2::select(place.cmpge(sides.edge), high.max(Vec2::ONE), high);
        let sided = Vec2::select(place.cmplt(sides.lower), low, fitted);
        Vec2::select(place.cmpge(sides.upper), high, sided)
    }
}

/// The places that go with the sides of the picture instead of being changed as the others.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SideChange {
    /// How far they go towards their side.
    pub room: Vec2,
    /// The places under it go with the left side or with the bottom.
    pub lower: Vec2,
    /// Those from it on go with the right side or with the top.
    pub upper: Vec2,
    /// How far from the middle a place is meant to be on the side, which it then reaches.
    pub edge: Vec2,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Filling, Fitting};

    /// Where a place goes on a picture twice as wide as the original one.
    fn applied(filling: Filling, place: [f32; 2]) -> [f32; 2] {
        let fitting = Fitting {
            filling,
            ..Fitting::default()
        };
        fitting.change(Vec2::new(2.0, 1.0)).apply(place.into()).into()
    }

    #[test]
    fn what_reaches_the_sides_opens_in_its_middle() {
        assert_eq!(applied(Filling::Whole, [0.25, 0.5]), [0.25, 0.5]);
        assert_eq!(applied(Filling::Across, [0.25, 0.5]), [0.5, 0.5]);
        assert_eq!(applied(Filling::Reaching, [0.25, 0.5]), [0.25, 0.5]);
        assert_eq!(applied(Filling::Reaching, [-0.5, 0.0]), [-1.0, 0.0]);
        assert_eq!(applied(Filling::Reaching, [0.49, 0.0]), [1.0, 0.0]);
    }
}
