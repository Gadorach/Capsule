use glam::Vec3;

/// Share of the slope of a place that the two next to it leave to it, and what a difference counts for.
const OWN_SHARE: f32 = 4.0;
const END_SHARE: f32 = 2.0;
const DIFFERENCE_SHARE: f32 = 3.0;

/// The smoothest curve that goes through some places.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct NaturalCurve {
    places: Vec<Vec3>,
    slopes: Vec<Vec3>,
}

impl NaturalCurve {
    /// The curve that goes through the places in turn.
    pub(super) fn through(places: Vec<Vec3>) -> Self {
        let last = places.len().saturating_sub(1);
        let mut shares: Vec<f32> = Vec::with_capacity(places.len());
        let mut slopes: Vec<Vec3> = Vec::with_capacity(places.len());
        for (index, &place) in places.iter().enumerate() {
            let before = index.checked_sub(1).map_or(place, |before| places[before]);
            let after = places.get(index + 1).copied().unwrap_or(place);
            let own = if index == 0 || index == last {
                END_SHARE
            } else {
                OWN_SHARE
            };
            let share = 1.0 / (own - shares.last().copied().unwrap_or_default());
            let left = slopes.last().copied().unwrap_or_default();
            shares.push(share);
            slopes.push((DIFFERENCE_SHARE * (after - before) - left) * share);
        }
        for index in (0..last).rev() {
            let after = slopes[index + 1];
            slopes[index] -= shares[index] * after;
        }
        Self { places, slopes }
    }

    /// The place `share` of the way from a place to the next one, if both exist.
    pub(super) fn at(&self, index: usize, share: f32) -> Option<Vec3> {
        let (from, to) = (*self.places.get(index)?, *self.places.get(index + 1)?);
        let (leaving, arriving) = (*self.slopes.get(index)?, *self.slopes.get(index + 1)?);
        let way = to - from;
        let square = DIFFERENCE_SHARE * way - 2.0 * leaving - arriving;
        let cube = leaving + arriving - 2.0 * way;
        Some(from + share * (leaving + share * (square + share * cube)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curve_goes_through_its_places_without_breaking() {
        let places = vec![Vec3::ZERO, Vec3::X, Vec3::new(1.0, 1.0, 0.0), Vec3::Y];
        let curve = NaturalCurve::through(places.clone());
        for (index, pair) in places.windows(2).enumerate() {
            let end = curve.at(index, 1.0).expect("a place");
            assert_eq!(curve.at(index, 0.0), Some(pair[0]));
            assert!(end.abs_diff_eq(pair[1], 1e-5), "{end}");
        }
        let step = 1e-3;
        let way = |index, from: f32, to: f32| {
            let [from, to] = [from, to].map(|share| curve.at(index, share).expect("a place"));
            (to - from) / step
        };
        let (before, after) = (way(0, 1.0 - step, 1.0), way(1, 0.0, step));
        assert!(before.abs_diff_eq(after, 1e-2), "{before} {after}");
        assert_eq!(curve.at(3, 0.0), None);
    }

    #[test]
    fn places_in_a_line_stay_in_a_line() {
        let curve = NaturalCurve::through((0..4).map(|place| Vec3::X * place as f32).collect());
        let middle = curve.at(1, 0.5).expect("a place");
        assert!(middle.abs_diff_eq(Vec3::X * 1.5, 1e-5), "{middle}");
    }
}
