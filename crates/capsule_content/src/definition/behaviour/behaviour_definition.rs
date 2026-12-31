use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::BehaviourPhase;

/// Where a transition leads to make a projectile disappear.
const END: &str = "end";

/// What a projectile does, one phase after the other.
///
/// The assignments change the fields of the projectile, and the values it keeps in `own`.
/// They can change the fields of the unit that has shot it with `unit`, and its memory with `memory`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BehaviourDefinition {
    /// Phase it starts with.
    pub first: String,
    /// Whether its assignments and its transitions see the units of the battle, except when the projectile appears.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sees_units: bool,
    /// Everything it can do, by name.
    pub phases: BTreeMap<String, BehaviourPhase>,
}

impl BehaviourDefinition {
    /// The first phase it leads to without having it, if any.
    #[must_use]
    pub fn missing_phase(&self) -> Option<&str> {
        let phases = self.phases.values();
        let ways_out = phases.flat_map(|phase| phase.transitions.values());
        let mut next = ways_out
            .map(|transition| transition.to.as_str())
            .filter(|&phase| phase != END)
            .chain([self.first.as_str()]);
        next.find(|&phase| !self.phases.contains_key(phase))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn behaviour(text: &str) -> BehaviourDefinition {
        toml::from_str(text).expect("a valid behaviour")
    }

    #[test]
    fn every_way_out_leads_to_a_phase_or_to_the_end() {
        let text = "first = 'grows'\n[phases.grows.transitions.over]\nto = 'fades'\nwhen = 'true'";
        assert_eq!(behaviour(text).missing_phase(), Some("fades"));
        let text = text.replace("fades", "end");
        assert_eq!(behaviour(&text).missing_phase(), None);
        assert_eq!(
            behaviour(&text.replace("grows'", "waits'")).missing_phase(),
            Some("waits")
        );
    }
}
