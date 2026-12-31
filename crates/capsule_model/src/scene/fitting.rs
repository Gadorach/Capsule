use glam::Vec2;

use super::{Filling, FittingChange, SideChange};

/// How far from the middle of what the original shows a point is meant to be on one of its sides, which are at 1.
const SIDE: f32 = 0.97;

/// Where something made for a picture of the original shape goes on a picture of another one.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Fitting {
    /// How it takes the room there is around it.
    pub filling: Filling,
    /// How far it goes with the sides of the picture, X to the right and Y upwards: from one side at -1 to the other
    /// at 1, staying in the middle at 0.
    pub hold: Vec2,
    /// Where something that reaches the sides opens, from the left side of what the original shows at -1 to its right
    /// side at 1.
    ///
    /// What is on the left of it goes with the left side of the picture, and the rest with the right one.
    pub seam: Option<f32>,
    /// Where something that reaches the sides opens upwards, from the bottom of what the original shows at -1 to its
    /// top at 1.
    ///
    /// What is under it goes with the bottom of the picture, and the rest with the top.
    pub seam_upwards: Option<f32>,
    /// How far from the middle the places that reach the sides are, for something larger than what the original shows,
    /// whose sides are at 1.
    pub rim: Option<f32>,
}

impl Fitting {
    /// What it does to the places on a picture that shows `spread` times what the original does.
    #[must_use]
    pub fn change(&self, spread: Vec2) -> FittingChange {
        let scale = match self.filling {
            Filling::Whole | Filling::Reaching => Vec2::ONE,
            Filling::Across => spread.with_y(1.0),
            Filling::Upwards => spread.with_x(1.0),
            Filling::Stretched => spread,
            Filling::Covering => Vec2::splat(spread.max_element()),
        };
        FittingChange {
            scale,
            shift: self.hold * (Vec2::ONE - scale / spread),
            sides: (self.filling == Filling::Reaching).then(|| self.side_change(spread)),
        }
    }

    fn side_change(&self, spread: Vec2) -> SideChange {
        let end = self.rim.unwrap_or(SIDE) / spread;
        let seam = self.seam.map(|seam| seam / spread.x);
        let seam_upwards = self.seam_upwards.map(|seam| seam / spread.y);
        let lower = Vec2::new(seam.unwrap_or(-end.x), seam_upwards.unwrap_or(-end.y));
        let upper = Vec2::new(seam.unwrap_or(end.x), seam_upwards.unwrap_or(end.y));
        // What goes with one side already does not reach the other one.
        let reaches = self.hold.cmpeq(Vec2::ZERO);
        SideChange {
            room: Vec2::ONE - spread.recip(),
            lower: Vec2::select(reaches, lower, Vec2::NEG_INFINITY),
            upper: Vec2::select(reaches, upper, Vec2::INFINITY),
            // A side the picture has no more room on stays as it is.
            edge: Vec2::select(spread.cmpgt(Vec2::ONE), end, Vec2::INFINITY),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: Vec2 = Vec2::new(2.0, 1.0);
    const HIGH: Vec2 = Vec2::new(1.0, 2.0);

    /// Where something is on a picture twice as wide, its place being the one the original gives it.
    fn place(filling: Filling, hold: [f32; 2], place: [f32; 2]) -> [f32; 2] {
        let hold = Vec2::from(hold);
        let fitting = Fitting {
            filling,
            hold,
            ..Fitting::default()
        };
        let change = fitting.change(WIDE);
        (Vec2::from(place) / WIDE * change.scale + change.shift).into()
    }

    #[test]
    fn what_is_held_goes_with_its_side() {
        assert_eq!(place(Filling::Whole, [0.0, 0.0], [-1.0, 1.0]), [-0.5, 1.0]);
        assert_eq!(place(Filling::Whole, [-1.0, 0.0], [-1.0, 1.0]), [-1.0, 1.0]);
        assert_eq!(place(Filling::Whole, [1.0, 0.0], [1.0, 1.0]), [1.0, 1.0]);
        assert_eq!(place(Filling::Whole, [1.0, 0.0], [-1.0, 1.0]), [0.0, 1.0]);
    }

    #[test]
    fn what_is_stretched_fills_the_picture() {
        for hold in [-1.0, 0.0, 1.0] {
            assert_eq!(place(Filling::Stretched, [hold, 0.0], [-1.0, 1.0]), [-1.0, 1.0]);
            assert_eq!(place(Filling::Across, [hold, 0.0], [1.0, 1.0]), [1.0, 1.0]);
        }
        assert_eq!(place(Filling::Upwards, [0.0, 0.0], [1.0, 1.0]), [0.5, 1.0]);
    }

    #[test]
    fn what_covers_the_picture_goes_beyond_it_on_two_sides() {
        assert_eq!(place(Filling::Covering, [0.0, 0.0], [1.0, 1.0]), [1.0, 2.0]);
        assert_eq!(place(Filling::Covering, [0.0, 1.0], [1.0, 1.0]), [1.0, 1.0]);
        assert_eq!(place(Filling::Covering, [0.0, -1.0], [1.0, -1.0]), [1.0, -1.0]);
    }

    #[test]
    fn only_what_reaches_goes_to_the_sides() {
        let reaching = Fitting {
            filling: Filling::Reaching,
            ..Fitting::default()
        };
        let sides = reaching.change(WIDE).sides.expect("it reaches the sides");
        assert_eq!(sides.room, Vec2::new(0.5, 0.0));
        assert_eq!([sides.lower, sides.upper], [-SIDE / WIDE, SIDE / WIDE]);
        assert_eq!(sides.edge, Vec2::new(SIDE / 2.0, f32::INFINITY));
        assert_eq!(Fitting::default().change(WIDE).sides, None);
    }

    #[test]
    fn what_is_held_by_a_side_does_not_reach_the_other_one() {
        let held = Fitting {
            filling: Filling::Reaching,
            hold: Vec2::Y,
            ..Fitting::default()
        };
        let sides = held.change(HIGH).sides.expect("it reaches the sides");
        assert_eq!([sides.lower.x, sides.upper.x], [-SIDE, SIDE]);
        assert_eq!([sides.lower.y, sides.upper.y], [f32::NEG_INFINITY, f32::INFINITY]);
    }

    #[test]
    fn what_is_larger_than_the_picture_reaches_the_sides_from_its_rim_on() {
        let large = Fitting {
            filling: Filling::Reaching,
            rim: Some(1.5),
            ..Fitting::default()
        };
        let sides = large.change(WIDE).sides.expect("it reaches the sides");
        assert_eq!([sides.lower.x, sides.upper.x, sides.edge.x], [-0.75, 0.75, 0.75]);
        assert_eq!(sides.room, Vec2::new(0.5, 0.0));
    }

    #[test]
    fn what_opens_does_so_at_its_seam() {
        let opened = Fitting {
            filling: Filling::Reaching,
            seam: Some(0.5),
            ..Fitting::default()
        };
        let sides = opened.change(WIDE).sides.expect("it reaches the sides");
        assert_eq!([sides.lower.x, sides.upper.x], [0.25, 0.25]);
        assert_eq!([sides.lower.y, sides.upper.y], [-SIDE, SIDE]);
    }

    #[test]
    fn what_opens_upwards_does_so_at_its_other_seam() {
        let opened = Fitting {
            filling: Filling::Reaching,
            seam_upwards: Some(0.5),
            ..Fitting::default()
        };
        let sides = opened.change(HIGH).sides.expect("it reaches the sides");
        assert_eq!([sides.lower.x, sides.upper.x], [-SIDE, SIDE]);
        assert_eq!([sides.lower.y, sides.upper.y], [0.25, 0.25]);
        assert_eq!(sides.room, Vec2::new(0.0, 0.5));
    }
}
