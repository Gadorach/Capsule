use glam::Vec3;

/// The box around some places.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    /// Lowest X, Y and Z.
    pub minimum: Vec3,
    /// Highest X, Y and Z.
    pub maximum: Vec3,
}

impl Bounds {
    /// The box around places, or nothing when there is none.
    #[must_use]
    pub fn of(places: impl IntoIterator<Item = Vec3>) -> Option<Self> {
        let places = places.into_iter().filter(|place| place.is_finite());
        places.fold(None, |bounds: Option<Self>, place| {
            let bounds = bounds.unwrap_or(Self {
                minimum: place,
                maximum: place,
            });
            Some(Self {
                minimum: bounds.minimum.min(place),
                maximum: bounds.maximum.max(place),
            })
        })
    }

    /// Whether another box is whole inside it.
    #[must_use]
    pub fn contains(&self, other: &Self) -> bool {
        self.minimum.cmple(other.minimum).all() && self.maximum.cmpge(other.maximum).all()
    }

    /// Its corners.
    #[must_use]
    pub fn corners(&self) -> [Vec3; 8] {
        let Self { minimum, maximum } = *self;
        [
            minimum,
            minimum.with_x(maximum.x),
            minimum.with_y(maximum.y),
            minimum.with_z(maximum.z),
            maximum.with_x(minimum.x),
            maximum.with_y(minimum.y),
            maximum.with_z(minimum.z),
            maximum,
        ]
    }

    /// Its middle.
    #[must_use]
    pub fn centre(&self) -> Vec3 {
        self.minimum.midpoint(self.maximum)
    }

    /// Radius of the ball around it.
    #[must_use]
    pub fn radius(&self) -> f32 {
        self.minimum.distance(self.maximum) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_goes_around_every_place_that_is_one() {
        let bounds = Bounds::of([Vec3::ONE, Vec3::NAN, Vec3::new(3.0, -1.0, 1.0)]).expect("a box");
        assert_eq!(bounds.minimum, Vec3::new(1.0, -1.0, 1.0));
        assert_eq!(bounds.centre(), Vec3::new(2.0, 0.0, 1.0));
        assert!((bounds.radius() - 2.0_f32.sqrt()).abs() < 1e-6);
        assert_eq!(Bounds::of([]), None);
        assert_eq!(Bounds::of(bounds.corners()), Some(bounds));
    }

    #[test]
    fn a_box_is_inside_a_larger_one() {
        let around = Bounds::of([Vec3::NEG_ONE, Vec3::ONE]).expect("a box");
        let inside = Bounds::of([Vec3::ZERO, Vec3::X]).expect("a box");
        assert!(around.contains(&inside) && around.contains(&around));
        assert!(!inside.contains(&around));
    }
}
