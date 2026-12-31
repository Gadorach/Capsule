use serde::{Deserialize, Serialize};

use super::{CarryRule, SizeBounds};

/// Size of a borg's body.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyDefinition {
    /// Size of the model, 1 being the size it is stored at.
    pub scale: f32,
    /// How small and how large hits can make it, if they can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sizes: Option<SizeBounds>,
    /// Height of the body.
    pub height: f32,
    /// Its largest dimension at that size, compared with the one of the usual borg.
    /// The effects that show what it does take it as their size.
    #[serde(default = "usual_bulk")]
    pub bulk: f32,
    /// Height of the hips.
    #[serde(default)]
    pub hip_height: f32,
    /// Height of the joints of the feet above the ground they stand on.
    #[serde(default)]
    pub ankle_height: f32,
    /// Width of the body, or 0 to show it by its height alone.
    #[serde(default)]
    pub width: f32,
    /// Height of the centre of the body.
    pub centre_height: f32,
    /// Radius of the sphere at its feet that stands on the obstacles, or 0 when the borg only stands on the stage.
    pub foot_radius: f32,
    /// Height of the centre of that sphere above the place of the borg.
    #[serde(default)]
    pub foot_height: f32,
    /// Joint of its head, or of what stands for it, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_joint: Option<usize>,
    /// Joint of its trunk, which what it gathers shows around, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trunk_joint: Option<usize>,
    /// Joint that what strikes the body low is under, or nothing when the centre of the body stands for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub middle_joint: Option<usize>,
    /// Tallest step the borg walks over.
    pub step_height: f32,
    /// How hard the borg is to push: of two borgs that touch, the lighter one moves the most.
    pub weight: f32,
    /// Steepest slope the borg lands on, in degrees.
    pub maximum_slope: f32,
    /// Steepest slope the borg lands on just after it walked off an edge, in degrees.
    pub edge_slope: f32,
    /// How far from its middle it rests on the ground, to its sides then ahead, when its body leans with the ground.
    #[serde(default)]
    pub support: Option<[f32; 2]>,
    /// When the others can stand on it.
    #[serde(default)]
    pub carries: CarryRule,
}

impl BodyDefinition {
    /// How far above an obstacle or another borg its place is when it stands there, or nothing if it never does.
    ///
    /// The centre of the sphere at its feet is on the surface then, when the model has the size it is stored at.
    #[must_use]
    pub fn footing(&self) -> Option<f32> {
        self.foothold().map(|foothold| foothold - self.sinking())
    }

    /// How far above it its place is when the sphere at its feet starts touching it, or nothing if it never does.
    #[must_use]
    pub fn foothold(&self) -> Option<f32> {
        (self.foot_radius > 0.0).then_some(self.foot_radius - self.foot_height)
    }

    /// How far the sphere at its feet goes into what it stands on: the radius of one that is not resized.
    #[must_use]
    pub fn sinking(&self) -> f32 {
        self.foot_radius / self.scale
    }

    /// The measures of the same body when its model has another size.
    #[must_use]
    pub fn of_size(&self, scale: f32) -> Self {
        let share = scale / self.scale;
        Self {
            scale,
            height: self.height * share,
            hip_height: self.hip_height * share,
            ankle_height: self.ankle_height * share,
            width: self.width * share,
            centre_height: self.centre_height * share,
            foot_radius: self.foot_radius * share,
            foot_height: self.foot_height * share,
            step_height: self.step_height * share,
            ..*self
        }
    }
}

const fn usual_bulk() -> f32 {
    1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(foot_radius: f32, foot_height: f32) -> BodyDefinition {
        BodyDefinition {
            scale: 1.0,
            sizes: None,
            height: 100.0,
            bulk: usual_bulk(),
            hip_height: 40.0,
            ankle_height: 0.0,
            width: 40.0,
            centre_height: 50.0,
            foot_radius,
            foot_height,
            head_joint: None,
            trunk_joint: None,
            middle_joint: None,
            step_height: 40.0,
            weight: 100.0,
            maximum_slope: 50.0,
            edge_slope: 30.0,
            support: None,
            carries: CarryRule::Never,
        }
    }

    #[test]
    fn the_place_of_a_borg_is_on_what_carries_it() {
        let body = body(5.0, 0.0);
        assert_eq!((body.footing(), body.foothold()), (Some(0.0), Some(5.0)));
    }

    #[test]
    fn a_borg_whose_foot_sphere_is_under_its_place_stands_higher() {
        let body = body(5.0, -60.0);
        assert_eq!((body.footing(), body.foothold()), (Some(60.0), Some(65.0)));
    }

    #[test]
    fn the_sphere_of_a_larger_borg_goes_no_further_into_what_carries_it() {
        let body = body(5.0, 0.0).of_size(3.0);
        assert_eq!((body.footing(), body.foothold()), (Some(10.0), Some(15.0)));
    }

    #[test]
    fn a_borg_without_a_foot_sphere_never_stands_on_another() {
        assert_eq!(body(0.0, 0.0).footing(), None);
    }
}
