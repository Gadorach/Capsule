use serde::Deserialize;

/// Which joint holds the trunk of a borg.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrunkBinding {
    /// The one of most borgs.
    pub joint: usize,
    /// The ones of the families that are built in another way.
    pub others: Vec<OtherTrunk>,
}

/// The joint of the trunk of some families.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OtherTrunk {
    /// Numbers of these families.
    pub families: Vec<u32>,
    /// The joint.
    pub joint: usize,
}

impl TrunkBinding {
    /// The joint of the borgs of a family.
    pub(super) fn of(&self, family: u32) -> usize {
        let mut others = self.others.iter();
        let other = others.find(|other| other.families.contains(&family));
        other.map_or(self.joint, |other| other.joint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn some_families_have_their_trunk_elsewhere() {
        let binding = TrunkBinding {
            joint: 3,
            others: vec![OtherTrunk {
                families: vec![5, 7],
                joint: 2,
            }],
        };
        assert_eq!([0, 5, 6, 7].map(|family| binding.of(family)), [3, 2, 3, 2]);
    }
}
