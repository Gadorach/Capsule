use serde::{Deserialize, Serialize};

const EVERYWHERE: [f32; 2] = [f32::NEG_INFINITY, f32::INFINITY];

/// A box around a borg, along the axes of one of its joints.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GunZone {
    /// Joint the distances are measured from.
    pub joint: usize,
    /// Lowest and highest distances along its first axis, or nothing for no limit.
    #[serde(default = "everywhere")]
    pub across: [f32; 2],
    /// Lowest and highest distances along its second axis.
    #[serde(default = "everywhere")]
    pub height: [f32; 2],
    /// Lowest and highest distances along its third axis.
    #[serde(default = "everywhere")]
    pub ahead: [f32; 2],
}

impl GunZone {
    /// Whether a place, given along the axes of the joint, is in the box.
    #[must_use]
    pub fn holds(&self, place: [f32; 3]) -> bool {
        let sides = [self.across, self.height, self.ahead];
        sides
            .iter()
            .zip(place)
            .all(|(&[lowest, highest], distance)| lowest <= distance && distance < highest)
    }
}

const fn everywhere() -> [f32; 2] {
    EVERYWHERE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zone_has_no_other_limit_than_the_ones_it_gives() {
        let zone: GunZone =
            toml::from_str("joint = 0\nacross = [0, inf]\nahead = [-400, 700]").expect("a zone");
        assert!(zone.holds([0.0, -5000.0, -400.0]));
        assert!(!zone.holds([-1.0, 0.0, 0.0]));
        assert!(!zone.holds([10.0, 0.0, 700.0]));
    }
}
