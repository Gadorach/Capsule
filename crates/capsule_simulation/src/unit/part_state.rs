use std::collections::BTreeMap;

use capsule_content::definition::borg::part::{DrawnPart, NeededAmmunition, PartDefinition, PartReturn};

use super::AmmunitionState;

/// Where a part of the body of a unit is in its growth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartState {
    /// What its size is multiplied by, 0 being nothing.
    size: f32,
    /// Ticks since the unit has lost it, if it has.
    missing: Option<u32>,
}

/// What decides which parts of a body are there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PartUse<'a> {
    /// Weapon the unit uses, by the number of the sequences.
    pub(crate) weapon: u32,
    /// What the unit can still shoot.
    pub(crate) ammunition: &'a BTreeMap<String, AmmunitionState>,
}

impl PartUse<'_> {
    fn count(&self, ammunition: &str) -> u32 {
        self.ammunition.get(ammunition).map_or(0, |state| state.count)
    }

    /// What a part needs, when the unit has not enough of it left.
    fn lack<'a>(&self, drawn: &'a DrawnPart) -> Option<&'a NeededAmmunition> {
        let needed = drawn.needs.as_ref();
        needed.filter(|needed| self.count(&needed.ammunition) < needed.count)
    }
}

impl PartState {
    /// A part that is there.
    pub(crate) const WHOLE: Self = Self {
        size: 1.0,
        missing: None,
    };

    /// What a unit starts with.
    pub(crate) fn new(part: &PartDefinition) -> Self {
        Self {
            size: part.first_size(),
            missing: None,
        }
    }

    /// Takes the part away.
    pub(crate) const fn lose(&mut self) {
        self.missing = Some(0);
    }

    /// Gives the part back.
    pub(crate) const fn regain(&mut self) {
        self.missing = None;
    }

    /// Whether the unit has lost it.
    #[must_use]
    pub const fn is_missing(&self) -> bool {
        self.missing.is_some()
    }

    /// Size it is shown with, 0 when it is not there.
    pub(crate) const fn shown_size(&self) -> f32 {
        if self.is_missing() { 0.0 } else { self.size }
    }

    /// Lets a tick pass for what the unit has lost, which can come back.
    pub(crate) fn come_back(&mut self, drawn: &DrawnPart, parts: PartUse) {
        if let Some(ticks) = self.missing {
            let ticks = ticks + 1;
            let is_back = drawn.returns.as_ref().is_some_and(|back| match back {
                PartReturn::AtOnce => true,
                PartReturn::Loaded(name) => parts.count(name) > 0,
                PartReturn::Full(name) => {
                    let ammunition = parts.ammunition.get(name);
                    ammunition.is_none_or(|state| state.count >= state.definition.maximum)
                }
                PartReturn::After(limit) => ticks >= *limit,
            });
            let is_back = is_back && parts.lack(drawn).is_none_or(|needed| !needed.holds_back);
            self.size = drawn.growth;
            self.missing = (!is_back).then_some(ticks);
        }
    }

    /// Lets a tick pass for the size of what is there.
    ///
    /// What comes back has already grown for one tick when it is seen again.
    pub(crate) fn grow(&mut self, drawn: &DrawnPart, parts: PartUse) {
        if self.is_missing() {
            return;
        }
        let lacking = parts.lack(drawn);
        self.size = lacking.map_or_else(|| drawn.next_size(self.size, parts.weapon), |needed| needed.size);
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::borg::combat::{AmmunitionDefinition, Reload};

    use super::*;

    const RESERVE: u32 = 4;

    /// The sizes a part shows at each tick, given the weapon and the shots left in it.
    fn sizes(drawn: &str, lost: bool, ticks: &[(u32, u32)]) -> Vec<f32> {
        let part = format!("part = 3\njoint = 7\n[drawn]\n{drawn}");
        let part: PartDefinition = toml::from_str(&part).expect("a valid part");
        let mut state = PartState::new(&part);
        if lost {
            state.lose();
        }
        let reserve = AmmunitionDefinition {
            initial: RESERVE,
            maximum: RESERVE,
            reload: Reload::WhenEmpty,
            reload_ticks: 60,
        };
        let shown = ticks.iter().map(|&(weapon, count)| {
            let left = AmmunitionState {
                count,
                ..AmmunitionState::new(reserve)
            };
            let parts = PartUse {
                weapon,
                ammunition: &BTreeMap::from([("shot".to_owned(), left)]),
            };
            let drawn = part.drawn.as_ref().expect("a drawn part");
            state.come_back(drawn, parts);
            state.grow(drawn, parts);
            state.shown_size()
        });
        shown.collect()
    }

    #[test]
    fn a_weapon_grows_while_it_is_used() {
        let drawn = "weapons = [1, 3]\ngrowth = 0.25\nvanishes_with = [0]";
        let used = [(1, 0), (3, 0), (2, 0), (1, 0), (0, 0)];
        assert_eq!(sizes(drawn, false, &used), [0.25, 0.5, 0.25, 0.5, 0.0]);
    }

    #[test]
    fn a_part_grows_to_its_own_size() {
        let drawn = "weapons = [3]\nsize = 1.5\ngrowth = 0.5\nvanishes_with = [0]";
        let used = [(3, 0), (3, 0), (3, 0), (3, 0), (0, 0)];
        assert_eq!(sizes(drawn, false, &used), [0.5, 1.0, 1.5, 1.5, 0.0]);
        assert_eq!(sizes("size = 1.5", false, &[(0, 0)]), [1.5]);
    }

    #[test]
    fn a_lost_part_waits_for_every_shot() {
        let drawn = "growth = 0.25\nreturns = { full = \"shot\" }";
        let shots = [(0, 3), (0, 0), (0, RESERVE), (0, RESERVE)];
        assert_eq!(sizes(drawn, true, &shots), [0.0, 0.0, 0.5, 0.75]);
        assert_eq!(sizes(drawn, false, &shots), [1.0; 4]);
    }

    #[test]
    fn a_lost_part_waits_for_its_ticks() {
        let drawn = "growth = 0.5\nreturns = { after = 3 }";
        assert_eq!(sizes(drawn, true, &[(0, 0); 4]), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(sizes("growth = 0.5", true, &[(0, 0); 4]), [0.0; 4]);
    }

    #[test]
    fn a_lost_part_can_also_wait_for_the_ammunition_it_stands_for() {
        let drawn = |more| {
            format!(
                "growth = 0.5\nreturns = {{ after = 2 }}\nneeds = {{ ammunition = \"shot\", count = 2, size = 0.25{more} }}"
            )
        };
        let shots = [(0, 0), (0, 1), (0, 1), (0, 2)];
        assert_eq!(sizes(&drawn(""), true, &shots), [0.0, 0.25, 0.25, 0.75]);
        let held = drawn(", holds_back = true");
        assert_eq!(sizes(&held, true, &shots), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(sizes(&held, false, &shots), [0.25, 0.25, 0.25, 0.75]);
    }

    #[test]
    fn a_part_is_small_without_its_ammunition() {
        let drawn = "growth = 0.25\nneeds = { ammunition = \"shot\", count = 2, size = 0.125 }";
        let shots = [(0, 2), (0, 1), (0, 1), (0, 2)];
        assert_eq!(sizes(drawn, false, &shots), [1.0, 0.125, 0.125, 0.375]);
    }
}
