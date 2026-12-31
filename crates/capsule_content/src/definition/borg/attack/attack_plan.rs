use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{AttackStage, PlanNumber};
use crate::definition::common::DefinitionId;

/// An attack of a borg, told as stages that follow one another.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttackPlan {
    /// Distance beyond which the unit attacks straight ahead, by its name among the ranges of the borg.
    ///
    /// Without it, the unit always attacks its target.
    #[serde(default)]
    pub range: Option<String>,
    /// Whether that distance counts the difference of height too.
    #[serde(default)]
    pub range_in_space: bool,
    /// Distance to the target on the ground under which the unit attacks straight ahead too, in widths of its body.
    #[serde(default)]
    pub nearest: f32,
    /// Ammunition without which the unit attacks straight ahead too.
    #[serde(default)]
    pub needs: Option<String>,
    /// Whether a unit without target attacks where it was going instead of where it looks.
    #[serde(default)]
    pub follows_way: bool,
    /// Ticks the unit cannot attack once the attack is over.
    #[serde(default)]
    pub recovery: u32,
    /// Whether the unit goes on with the speeds it had.
    #[serde(default)]
    pub keeps_speed: bool,
    /// Whether what slowed the unit down before the attack goes on doing it, without the speeds it had.
    #[serde(default)]
    pub keeps_acceleration: bool,
    /// Whether the legs take the pose too, as long as the unit stands still, when the upper body attacks.
    #[serde(default)]
    pub covers_legs: bool,
    /// Gun that aims at the target instead of the upper body, by its name in the borg.
    #[serde(default)]
    pub gun: Option<String>,
    /// Guns among which the first one that covers the place of the target is that gun, if any.
    /// Without any, they are the ones of the role whose stages it goes through.
    #[serde(default)]
    pub guns: Vec<String>,
    /// Role whose stages the attack goes through instead of its own.
    #[serde(default)]
    pub like: Option<String>,
    /// What the unit shoots instead of what the stages say, or an empty name to shoot nothing.
    #[serde(default)]
    pub fires: Option<String>,
    /// Whether the attack goes on from another one, keeping the count of what it has repeated.
    #[serde(default)]
    pub goes_on: bool,
    /// Name of the stage the attack starts with, or nothing for the first one.
    #[serde(default)]
    pub first: Option<String>,
    /// Name of the stage it starts with instead, when it follows a shot without a tick of rest.
    #[serde(default)]
    pub after_shot: Option<String>,
    /// Name of the stage it starts with instead, when the sequence of the legs lets the unit aim.
    #[serde(default)]
    pub when_legs_aim: Option<String>,
    /// How many shots leave until the unit has rested for a tick, the one that empties its magazine being the last.
    ///
    /// The attack goes on without shooting after them.
    #[serde(default)]
    pub series: Option<PlanNumber>,
    /// What shows that the unit dashes, instead of dust on the floor or a ring in the air, or `none`.
    #[serde(default)]
    pub dash_effect: Option<DefinitionId>,
    /// Whether the near attack that takes the place of this one is the one of the air, wherever the unit is.
    #[serde(default)]
    pub leaves_floor: bool,
    /// Whether the attack of the air takes the place of this one until the boost of the unit sets off.
    #[serde(default)]
    pub waits_for_boost: bool,
    /// Whether what the attack spends only starts to come back once the attack is over.
    #[serde(default)]
    pub holds_spent: bool,
    /// Whether the unit raises dust as it slides on the floor, or nothing to do it when the attack starts there.
    #[serde(default)]
    pub raises_dust: Option<bool>,
    /// Whether the body of the unit loses half of its tilt at each tick, before the stage turns it.
    #[serde(default)]
    pub halves_tilt: bool,
    /// What the unit does, one stage after the other.
    #[serde(default)]
    pub stages: Vec<AttackStage>,
}

impl AttackPlan {
    /// The first plan a borg needs without having it, by its role, if any.
    ///
    /// Each of its `roles` that an action with a plan plays needs one, and so does each plan that goes through the
    /// stages of another one.
    pub fn missing<'a>(
        plans: &'a BTreeMap<String, Self>,
        roles: &'a BTreeMap<String, DefinitionId>,
        is_planned: impl Fn(&DefinitionId) -> bool,
    ) -> Option<&'a str> {
        let told = roles.iter().filter(|(_, action)| is_planned(action));
        let told = told.map(|(role, _)| role.as_str());
        let mut needed = told.chain(plans.values().filter_map(|plan| plan.like.as_deref()));
        needed.find(|&role| !plans.contains_key(role))
    }
}

#[cfg(test)]
mod tests {
    use super::super::{MarkSign, MarkValue, StageTracking};
    use super::*;

    #[test]
    fn a_stage_only_tells_what_is_not_usual() {
        let text = "
            range = 'near'
            [[stages]]
            sequence = 'near_0'
            turns = 'always'
            exits = [{ aimed = true }, { ticks = 60 }]
            [[stages]]
            start = { way_ticks = 20 }
            exits = [{ mark = 'negative', link = 2, to = ['second'] }]
        ";
        let plan: AttackPlan = toml::from_str(text).expect("a valid plan");
        let [first, second] = plan.stages.as_slice() else {
            panic!("two stages");
        };
        assert_eq!(first.turns, StageTracking::Always);
        assert_eq!((second.damping, second.pace.usual), (1.0, 1.0));
        assert_eq!(second.exits[0].mark, Some(MarkValue::Sign(MarkSign::Negative)));
        assert_eq!(second.exits[0].link, Some(MarkValue::Exactly(2)));
        assert!(second.exits[0].ticks.is_none());
    }

    #[test]
    fn a_planned_action_needs_the_plan_of_its_role() {
        let roles = |roles: &[(&str, &str)]| -> BTreeMap<_, _> {
            let action = |name: &str| name.parse().expect("a valid name");
            let roles = roles.iter();
            roles
                .map(|&(role, name)| (role.to_owned(), action(name)))
                .collect()
        };
        let plans = |text| toml::from_str::<BTreeMap<String, AttackPlan>>(text).expect("valid plans");
        let is_planned = |action: &DefinitionId| action.as_str() == "planned_special";
        let own = plans("[beam]\n[special]\nlike = 'beam'");

        let ground = roles(&[("special", "planned_special"), ("near", "near_combo")]);
        assert_eq!(AttackPlan::missing(&own, &ground, is_planned), None);
        let air = roles(&[
            ("special", "planned_special"),
            ("special_in_air", "planned_special"),
        ]);
        assert_eq!(
            AttackPlan::missing(&own, &air, is_planned),
            Some("special_in_air")
        );
        let other = plans("[special]\nlike = 'beam'");
        assert_eq!(AttackPlan::missing(&other, &ground, is_planned), Some("beam"));
    }

    #[test]
    fn a_borg_can_name_the_numbers_of_a_plan_that_others_share() {
        let text = "
            [[stages]]
            start = { way_ticks = 20, renews = true, highest_speed = 'strike_speed' }
            mash = { gains = [2], most = 'whirl_most' }
            exits = [{ loops = 'whirl_loops' }, { signal = 5 }, { reach = 'strike_reach', ticks = 'approach_ticks' }]
            [[stages]]
            start = { thrust = 'leap_thrust', dive = { least = 0, blind = 45 }, takes_drive = true }
            keeps_acceleration = true
        ";
        let plan: AttackPlan = toml::from_str(text).expect("a valid plan");
        let stage = &plan.stages[0];
        assert!(stage.start.renews);
        assert_eq!(
            stage.start.highest_speed,
            Some(PlanNumber::Named("strike_speed".to_owned()))
        );
        assert_eq!(
            stage.exits[0].loops,
            Some(PlanNumber::Named("whirl_loops".to_owned()))
        );
        assert_eq!(stage.exits[1].signal, Some(5));
        assert_eq!(
            stage.exits[2].reach,
            Some(PlanNumber::Named("strike_reach".to_owned()))
        );
        assert_eq!(
            stage.exits[2].ticks,
            Some(PlanNumber::Named("approach_ticks".to_owned()))
        );
        let start = &plan.stages[1].start;
        assert_eq!(start.thrust, Some(PlanNumber::Named("leap_thrust".to_owned())));
        assert_eq!(start.dive.map(|dive| dive.blind), Some(45.0));
        assert!(start.takes_drive);
        assert!(plan.stages[1].keeps_acceleration);
    }

    #[test]
    fn a_plan_can_be_written_back() {
        let plan = AttackPlan {
            stages: vec![AttackStage::default()],
            ..AttackPlan::default()
        };
        let text = toml::to_string(&plan).expect("a table");
        assert_eq!(toml::from_str(&text), Ok(plan));
    }

    #[test]
    fn an_unknown_word_is_a_mistake() {
        let text = "stages = [{ sequance = 'near_0' }]";
        assert!(toml::from_str::<AttackPlan>(text).is_err());
    }
}
