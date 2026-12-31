use glam::Vec2;

/// How a piece takes more room than it was made for, its corners and the thickness of its sides staying the same.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Widening {
    /// How far from its middle a place is on a side, along the X and Y axes of the scene.
    pub rim: Vec2,
    /// How far each side goes away from the middle.
    pub room: Vec2,
}

impl Widening {
    /// How far a place moves, `away` being where it is from the middle.
    #[must_use]
    pub fn shift(&self, away: Vec2) -> Vec2 {
        Vec2::select(away.abs().cmpgt(self.rim), self.room * away.signum(), Vec2::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_sides_go_away_from_the_middle() {
        let widening = Widening {
            rim: Vec2::new(10.0, 20.0),
            room: Vec2::new(3.0, 4.0),
        };
        let shift = |x, y| widening.shift(Vec2::new(x, y)).to_array();
        assert_eq!(shift(0.0, 0.0), [0.0, 0.0]);
        assert_eq!(shift(11.0, 5.0), [3.0, 0.0]);
        assert_eq!(shift(-11.0, 21.0), [-3.0, 4.0]);
        assert_eq!(shift(5.0, -21.0), [0.0, -4.0]);
    }
}
