use serde::{Deserialize, Serialize};

/// How the camera keeps the target of a unit in front of it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetView {
    /// Fastest turn to a new target in a tick, in degrees.
    pub turn_limit: f32,
    /// Share of the way to its place the camera covers each tick while it turns to a new target.
    pub turn_follow: f32,
    /// How it follows the target it faces when it is this near to the unit, or nearer.
    pub near: DistanceFollow,
    /// How it follows the target it faces when it is this far from the unit, or farther.
    pub far: DistanceFollow,
}

/// How fast a camera at some distance goes to its place.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DistanceFollow {
    /// Distance from the camera to the unit.
    pub distance: f32,
    /// Share of the way to its place it covers each tick.
    pub follow: f32,
}

impl TargetView {
    /// Share of the way to its place a camera at a distance from the unit covers each tick.
    #[must_use]
    pub fn follow(&self, distance: f32) -> f32 {
        let (near, far) = (self.near, self.far);
        if distance <= near.distance {
            near.follow
        } else if distance >= far.distance {
            far.follow
        } else {
            let share = (distance - near.distance) / (far.distance - near.distance);
            near.follow + (far.follow - near.follow) * share
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_that_is_farther_follows_less() {
        let view = TargetView {
            turn_limit: 30.0,
            turn_follow: 0.5,
            near: DistanceFollow {
                distance: 100.0,
                follow: 0.5,
            },
            far: DistanceFollow {
                distance: 300.0,
                follow: 0.1,
            },
        };
        assert_eq!(
            [50.0, 100.0, 300.0, 900.0].map(|distance| view.follow(distance)),
            [0.5, 0.5, 0.1, 0.1]
        );
        assert!((view.follow(200.0) - 0.3).abs() < 1e-6);
    }
}
