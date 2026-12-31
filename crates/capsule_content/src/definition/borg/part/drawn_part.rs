use serde::{Deserialize, Serialize};

use super::{NeededAmmunition, PartReturn};

/// Weapon of a unit that has not drawn another one.
const NO_WEAPON: u32 = 0;

/// When a part that is not always there is on the body of the unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawnPart {
    /// Weapons that go with it, by the number the sequences give them, 0 being none.
    /// It goes with all of them when none is named.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weapons: Vec<u32>,
    /// What its size is multiplied by once it has grown.
    #[serde(default = "whole")]
    pub size: f32,
    /// What it gains of that at each tick when it appears, and loses when it goes away.
    #[serde(default = "whole")]
    pub growth: f32,
    /// Weapons at which it goes away at once instead of shrinking.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vanishes_with: Vec<u32>,
    /// Ammunition without which it does not grow, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<NeededAmmunition>,
    /// When it comes back by itself once the unit has lost it.
    /// Without it, the thing it has become gives it back when it is over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returns: Option<PartReturn>,
}

impl DrawnPart {
    /// Whether it goes with a weapon.
    fn goes_with(&self, weapon: u32) -> bool {
        self.weapons.is_empty() || self.weapons.contains(&weapon)
    }

    /// What its size is multiplied by before the unit has held any weapon, 0 being nothing.
    #[must_use]
    pub fn first_size(&self) -> f32 {
        if self.goes_with(NO_WEAPON) { self.size } else { 0.0 }
    }

    /// The same a tick later, while the unit holds a weapon.
    #[must_use]
    pub fn next_size(&self, size: f32, weapon: u32) -> f32 {
        if self.goes_with(weapon) {
            (size + self.growth).min(self.size)
        } else if self.vanishes_with.contains(&weapon) {
            0.0
        } else {
            (size - self.growth).max(0.0)
        }
    }
}

/// Size of the part of the model, which a part that appears at once gains in a tick.
const fn whole() -> f32 {
    1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_grows_with_its_weapon_and_goes_away_with_the_others() {
        let part: DrawnPart =
            toml::from_str("weapons = [1]\ngrowth = 0.25\nvanishes_with = [0]").expect("a valid part");
        assert_eq!((part.next_size(0.5, 1), part.next_size(1.0, 1)), (0.75, 1.0));
        assert_eq!((part.next_size(0.5, 2), part.next_size(0.0, 2)), (0.25, 0.0));
        assert_eq!(part.next_size(1.0, NO_WEAPON), 0.0);
        assert_eq!(part.first_size(), 0.0);
    }

    #[test]
    fn a_part_grows_to_its_own_size() {
        let part: DrawnPart = toml::from_str("size = 1.5\ngrowth = 0.25").expect("a valid part");
        assert_eq!((part.first_size(), part.next_size(1.5, 1)), (1.5, 1.5));
        assert_eq!(part.next_size(1.125, 1), 1.375);
    }
}
