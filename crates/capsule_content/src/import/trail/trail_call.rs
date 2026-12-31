use serde::Deserialize;

use crate::import::BorgKind;
use crate::import::imported_step::ImportedStep;
use crate::import::unit_sounds::ScriptCall;

/// What the scripts of some borgs ask for when their weapons start leaving trails, or stop.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrailCall {
    /// The borgs.
    pub borgs: Vec<BorgKind>,
    /// Number of what their scripts ask their program for, unless they only say what they use.
    #[serde(default)]
    pub call: Option<u8>,
    /// Number that goes with it, or nothing when any does.
    #[serde(default)]
    pub value: Option<u8>,
    /// Number of the weapon they draw, or nothing when any does.
    #[serde(default)]
    pub weapon: Option<u8>,
    /// Number of what their equipment does, or nothing when any does.
    #[serde(default)]
    pub equipment: Option<u8>,
    /// The trails that start, by number, or none when all of them end.
    #[serde(default)]
    pub starts: Vec<u32>,
    /// The trails whose colours the teams after the first one have instead, in the same order, if they have others.
    #[serde(default)]
    pub other_teams: Vec<u32>,
    /// Part of the body that leaves them, instead of their joint.
    #[serde(default)]
    pub part: Option<String>,
}

impl TrailCall {
    /// The trails that start, with their names in the borg, their numbers and those of the ones that give the colours of
    /// the other teams.
    pub(in crate::import) fn trails(&self) -> impl Iterator<Item = (String, u32, Option<u32>)> {
        self.starts.iter().enumerate().map(|(position, &record)| {
            (
                self.trail_name(record),
                record,
                self.other_teams.get(position).copied(),
            )
        })
    }

    /// Name in the borg of a trail that this starts, by its number.
    pub(in crate::import) fn trail_name(&self, record: u32) -> String {
        match &self.part {
            Some(part) => format!("{part}_trail_{record}"),
            None => Self::name_of(record),
        }
    }

    /// Name in the borg of a trail that its joint leaves, by its number.
    pub(in crate::import) fn name_of(record: u32) -> String {
        format!("trail_{record}")
    }

    /// Whether something a script asks for is this.
    pub(in crate::import) fn answers(&self, call: ScriptCall) -> bool {
        self.call == Some(call.number) && self.value.is_none_or(|value| value == call.value)
    }

    /// Whether what a step says about the weapons and the equipment is this.
    pub(in crate::import) fn is_said_by(&self, step: &ImportedStep) -> bool {
        let says = |wanted: Option<u8>, said: Option<u8>| wanted.is_none() || wanted == said;
        self.call.is_none() && says(self.weapon, step.weapon) && says(self.equipment, step.equipment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(text: &str) -> TrailCall {
        toml::from_str(&format!("borgs = [\"pl0a00\"]\n{text}")).expect("a valid call")
    }

    #[test]
    fn a_call_without_value_answers_all_those_of_its_number() {
        let asked = [(1, 0), (1, 2), (2, 0)].map(|(number, value)| ScriptCall { number, value });
        let answers = |text| asked.map(|asked| call(text).answers(asked));
        assert_eq!(answers("call = 1"), [true, true, false]);
        assert_eq!(answers("call = 1\nvalue = 2"), [false, true, false]);
        assert_eq!(answers("equipment = 1"), [false; 3]);
    }

    #[test]
    fn the_same_trail_has_a_name_for_each_part_that_leaves_it() {
        let named = |text| call(text).trails().collect::<Vec<_>>();
        assert_eq!(
            named("starts = [4, 5]"),
            [("trail_4".into(), 4, None), ("trail_5".into(), 5, None)]
        );
        assert_eq!(
            named("starts = [4]\nother_teams = [8]\npart = \"disc\""),
            [("disc_trail_4".into(), 4, Some(8))]
        );
    }

    #[test]
    fn a_step_says_what_the_weapon_and_the_equipment_do_together() {
        let step = |weapon, equipment| ImportedStep {
            weapon,
            equipment,
            ..ImportedStep::default()
        };
        let both = call("weapon = 1\nequipment = 2");
        assert!(both.is_said_by(&step(Some(1), Some(2))));
        assert!(!both.is_said_by(&step(Some(1), None)));
        assert!(!call("call = 1").is_said_by(&step(Some(1), Some(2))));
    }
}
