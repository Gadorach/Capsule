use serde::Deserialize;

use crate::definition::borg::combat::{HeadLook, HeadSweep};

/// Which borgs turn their head to their target.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeadBinding {
    /// Numbers of the builds of these borgs.
    pub builds: Vec<u8>,
    /// Joint whose directions the turns are measured from.
    pub holder: usize,
}

impl HeadBinding {
    /// How the head of a borg of a build turns to the left and downwards, if it does.
    pub(super) fn look(&self, build: u8, [yaw, pitch]: [HeadSweep; 2]) -> Option<HeadLook> {
        self.builds.contains(&build).then_some(HeadLook {
            holder: self.holder,
            yaw,
            pitch,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_some_builds_turn_their_head() {
        let binding = HeadBinding {
            builds: vec![2],
            holder: 3,
        };
        let sweep = |turned| HeadSweep {
            seen: [-90.0, 90.0],
            turned,
        };
        let sweeps = [sweep([-60.0, 60.0]), sweep([-45.0, 10.0])];
        let look = binding.look(2, sweeps).expect("a head that turns");
        assert_eq!((look.holder, look.yaw, look.pitch), (3, sweeps[0], sweeps[1]));
        assert_eq!(binding.look(1, sweeps), None);
    }
}
