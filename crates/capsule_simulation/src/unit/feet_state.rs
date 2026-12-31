use capsule_content::definition::borg::sequence::FeetHeight;

/// Share of the height of the feet in the pose, until a step says otherwise.
const USUAL_SHARE: f32 = 1.0;

/// What a sequence has said of the feet of a unit since its last clip started.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeetState {
    /// Height that takes the place of the one of the pose, for a unit of the usual size.
    fixed: Option<f32>,
    /// Share of the height of the pose.
    share: f32,
}

impl Default for FeetState {
    fn default() -> Self {
        Self {
            fixed: None,
            share: USUAL_SHARE,
        }
    }
}

impl FeetState {
    /// Follows what a step says.
    pub(super) const fn follow(&mut self, height: FeetHeight) {
        self.fixed = match height {
            FeetHeight::Fixed(height) => Some(height),
            FeetHeight::Share(_) | FeetHeight::Pose => None,
        };
        if let FeetHeight::Share(share) = height {
            self.share = share;
        }
    }

    /// Height of the feet of a unit as large as `size`, whose pose gives the height `of_pose`.
    pub(super) fn height(self, size: f32, of_pose: impl FnOnce() -> f32) -> f32 {
        self.fixed
            .map_or_else(|| of_pose() * self.share, |height| height * size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: f32 = 2.0;
    const OF_POSE: f32 = 30.0;

    fn height(steps: &[FeetHeight]) -> f32 {
        let mut feet = FeetState::default();
        steps.iter().for_each(|&step| feet.follow(step));
        feet.height(SIZE, || OF_POSE)
    }

    #[test]
    fn the_feet_are_those_of_the_pose_until_a_step_says_otherwise() {
        assert_eq!(height(&[]), OF_POSE);
        assert_eq!(height(&[FeetHeight::Fixed(55.0)]), 110.0);
        assert_eq!(height(&[FeetHeight::Fixed(55.0), FeetHeight::Pose]), OF_POSE);
    }

    #[test]
    fn a_share_stays_after_a_height_of_its_own() {
        let half = FeetHeight::Share(0.5);
        assert_eq!(height(&[FeetHeight::Fixed(55.0), half]), 15.0);
        assert_eq!(height(&[half, FeetHeight::Fixed(55.0), FeetHeight::Pose]), 15.0);
    }
}
