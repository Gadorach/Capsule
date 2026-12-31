use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::definition::common::DefinitionId;

/// How the camera slowly goes back to a unit that something has sent to another place.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeldView {
    /// Share of the way to the unit the camera looks along in each tick, over the floor.
    pub follow: f32,
    /// Ticks it still does so for once a condition of the unit has ended, by the name of the condition.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub conditions: BTreeMap<DefinitionId, u32>,
    /// Ticks it still does so once the unit has played a role out of sight, by the name of the role.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub roles: BTreeMap<String, u32>,
    /// Share of the excess the camera covers each tick when it is too far once nothing holds it any more.
    pub return_follow: f32,
}

impl HeldView {
    /// Ticks the camera is held for after the end of one of the conditions a unit has, if one holds it.
    ///
    /// `hidden_role` is what the unit plays while nobody sees it.
    pub fn ticks_after<'a>(
        &self,
        conditions: impl IntoIterator<Item = &'a str>,
        hidden_role: Option<&str>,
    ) -> Option<u32> {
        let ticks = conditions.into_iter().filter_map(|name| {
            let mut held = self.conditions.iter();
            held.find(|(condition, _)| condition.as_str() == name)
        });
        let role = hidden_role.and_then(|role| self.roles.get(role));
        ticks.map(|(_, ticks)| ticks).chain(role).max().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_conditions_and_the_hidden_roles_of_the_lists_hold_the_camera() {
        let view = "
            follow = 0.1
            conditions = { displaced = 30 }
            roles = { lifted = 10 }
            return_follow = 0.2
        ";
        let view: HeldView = toml::from_str(view).expect("a view");
        assert_eq!(view.ticks_after(["dizzy", "displaced"], None), Some(30));
        assert_eq!(view.ticks_after(["dizzy"], None), None);
        assert_eq!(view.ticks_after(["dizzy"], Some("lifted")), Some(10));
        assert_eq!(view.ticks_after(["displaced"], Some("lifted")), Some(30));
        assert_eq!(view.ticks_after([], Some("dash")), None);
    }
}
