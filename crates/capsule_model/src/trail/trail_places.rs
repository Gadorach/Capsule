use std::collections::VecDeque;

use glam::Vec3;

use super::{TrailCarrier, TrailShape};

/// Ticks after which a trail has two places.
const FIRST_SIGHT: u32 = 2;

/// The last places of the two ends of a trail.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrailPlaces {
    /// From the last one to the oldest one.
    places: VecDeque<[Vec3; 2]>,
    ticks: u32,
}

impl TrailPlaces {
    /// Follows what leaves the trail for one tick.
    pub fn advance(&mut self, shape: &TrailShape, carrier: TrailCarrier) {
        let place = carrier.ends(shape);
        self.places.push_front(place);
        // The first place stands for all those before it, and one more shows where each one comes from.
        self.places.resize(shape.length + 2, place);
        self.ticks = self.ticks.saturating_add(1);
    }

    /// Its places between the last two ticks, from the last one on, `share` going from 0 to 1.
    ///
    /// There are none until it has gone from a place to another.
    #[must_use]
    pub fn between(&self, share: f32) -> Vec<[Vec3; 2]> {
        if self.ticks < FIRST_SIGHT {
            return Vec::new();
        }
        let places = self.places.iter().zip(self.places.iter().skip(1));
        places
            .map(|(to, from)| [0, 1].map(|end| from[end].lerp(to[end], share)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use glam::Affine3A;

    use super::*;

    const BLADE: TrailShape = TrailShape {
        ends: [Vec3::ZERO, Vec3::new(0.0, 0.0, 2.0)],
        length: 2,
        follows_base: false,
        lies_across: false,
    };

    fn at(place: f32) -> TrailCarrier {
        TrailCarrier {
            placement: Affine3A::from_translation(Vec3::X * place),
            base: Affine3A::from_translation(Vec3::X * place),
            movement: Vec3::X,
        }
    }

    #[test]
    fn a_trail_shows_its_last_places_once_it_has_moved() {
        let mut trail = TrailPlaces::default();
        trail.advance(&BLADE, at(1.0));
        assert!(trail.between(1.0).is_empty());
        trail.advance(&BLADE, at(2.0));
        let hilts = |trail: &TrailPlaces, share| -> Vec<_> {
            let places = trail.between(share);
            places.iter().map(|[hilt, _]| hilt.x).collect()
        };
        assert_eq!(hilts(&trail, 1.0), [2.0, 1.0, 1.0]);
        assert_eq!(hilts(&trail, 0.5), [1.5, 1.0, 1.0]);
        for place in [3.0, 4.0] {
            trail.advance(&BLADE, at(place));
        }
        assert_eq!(hilts(&trail, 1.0), [4.0, 3.0, 2.0]);
        assert_eq!(trail.between(1.0)[0][1], Vec3::new(4.0, 0.0, 2.0));
    }

    #[test]
    fn a_trail_that_goes_with_its_base_only_shows_what_the_weapon_does() {
        let shape = TrailShape {
            follows_base: true,
            ..BLADE
        };
        let mut trail = TrailPlaces::default();
        for place in [1.0, 5.0] {
            trail.advance(&shape, at(place));
        }
        assert!(trail.between(1.0).iter().all(|[hilt, _]| *hilt == Vec3::ZERO));
    }

    #[test]
    fn a_trail_across_its_way_is_not_turned_by_what_leaves_it() {
        let shape = TrailShape {
            lies_across: true,
            ..BLADE
        };
        let mut trail = TrailPlaces::default();
        for _ in 0..2 {
            trail.advance(&shape, at(1.0));
        }
        let [hilt, tip] = trail.between(1.0)[0];
        assert!((tip - hilt).abs_diff_eq(Vec3::X * 2.0, 1e-5));
    }
}
