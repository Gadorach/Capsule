use super::{PieceAnimation, RootMotion};

/// Position of the joint that carries the others.
pub(super) const ROOT: usize = 0;
/// Position of the joint that carries the whole body, whose height depends on the size of the body.
const BODY: usize = 1;

/// How a body plays a movement that was not made for it alone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyMotion {
    /// How much its first joint does of it.
    pub root: RootMotion,
    /// Size of the body compared with the one the movement was made for.
    pub size: f32,
}

impl BodyMotion {
    /// What the position that the movement gives to a joint is multiplied by.
    #[must_use]
    pub fn reach(&self, joint: usize) -> f32 {
        match (joint, self.root) {
            (BODY, _) | (ROOT, RootMotion::Travel) => self.size,
            _ => 1.0,
        }
    }

    /// The same for a joint that is where a movement puts it, one that the movement does not move staying at rest.
    #[must_use]
    pub fn reach_in(&self, animation: &PieceAnimation, joint: usize) -> f32 {
        if animation.joints.contains_key(&joint) {
            self.reach(joint)
        } else {
            1.0
        }
    }
}

impl Default for BodyMotion {
    /// All of the movement, as it is.
    fn default() -> Self {
        Self {
            root: RootMotion::Whole,
            size: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_body_goes_further_and_is_carried_higher() {
        let reach = |root| [0, 1, 2].map(|joint| BodyMotion { root, size: 2.0 }.reach(joint));
        assert_eq!(reach(RootMotion::Travel), [2.0, 2.0, 1.0]);
        assert_eq!(reach(RootMotion::Whole), [1.0, 2.0, 1.0]);
    }
}
