use std::collections::BTreeMap;

use capsule_content::definition::GroupDefinition;
use capsule_content::definition::battle::{BattlePlan, WaveAct, WaveSource};
use capsule_content::definition::common::DefinitionId;

/// Chooses the borgs of the groups of a plan, the same number deciding for all of them.
///
/// A group that does not exist stays as it is.
pub fn draw_groups(plan: &mut BattlePlan, groups: &BTreeMap<DefinitionId, GroupDefinition>, number: usize) {
    choose_groups(plan, groups, number as u64);
}

/// The first draw chooses groups even when there are no waves. The second
/// seeds the forces. Use the same width as 64-bit desktop on every target.
#[must_use]
pub fn draw_forces(
    plan: &mut BattlePlan,
    groups: &BTreeMap<DefinitionId, GroupDefinition>,
    chance: &mut fastrand::Rng,
) -> u64 {
    choose_groups(plan, groups, chance.u64(..));
    chance.u64(..)
}

fn choose_groups(plan: &mut BattlePlan, groups: &BTreeMap<DefinitionId, GroupDefinition>, number: u64) {
    let tracks = plan.teams.iter_mut().flat_map(|team| &mut team.waves);
    for step in tracks.flatten() {
        let WaveAct::Send(unit) = &mut step.act else {
            continue;
        };
        let WaveSource::Group(group) = &unit.source else {
            continue;
        };
        let borgs = groups.get(group).map(|group| &group.borgs);
        let drawn = borgs
            .filter(|borgs| !borgs.is_empty())
            .map(|borgs| &borgs[(number % borgs.len() as u64) as usize]);
        if let Some(borg) = drawn {
            unit.source = WaveSource::Borg(borg.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::battle::{TeamPlan, WaveStep, WaveUnit};

    use super::*;

    fn id(name: &str) -> DefinitionId {
        name.parse().expect("a valid name")
    }

    #[test]
    fn one_number_decides_for_every_group() {
        let step = |group| WaveStep {
            delay: 0,
            wait: 0,
            most_units: 0,
            most_special: 0,
            act: WaveAct::Send(WaveUnit {
                source: WaveSource::Group(id(group)),
                level: 0,
                commander: None,
                skill: 0,
                manner: 0,
                engagement: Default::default(),
                refusals: Vec::new(),
                is_special: false,
                is_marked: false,
                start: Default::default(),
            }),
        };
        let mut plan = BattlePlan {
            wave_colours: Vec::new(),
            mission: None,
            stage: id("stage"),
            obstacles: None,
            rules: None,
            music: None,
            objective: None,
            commanders_speak: false,
            ending: Default::default(),
            teams: vec![TeamPlan {
                waves: vec![vec![step("two"), step("three"), step("unknown")]],
                ..TeamPlan::default()
            }],
        };
        let group = |borgs: &[&str]| GroupDefinition {
            borgs: borgs.iter().map(|borg| id(borg)).collect(),
        };
        let groups = BTreeMap::from([
            (id("two"), group(&["a", "b"])),
            (id("three"), group(&["c", "d", "e"])),
        ]);
        let mut wide = plan.clone();
        choose_groups(&mut wide, &groups, 1 << 32);
        let WaveAct::Send(unit) = &wide.teams[0].waves[0][1].act else {
            unreachable!()
        };
        assert_eq!(unit.source, WaveSource::Borg(id("d")));
        draw_groups(&mut plan, &groups, 5);
        let sources: Vec<_> = plan.teams[0].waves[0]
            .iter()
            .map(|step| match &step.act {
                WaveAct::Send(unit) => unit.source.clone(),
                _ => unreachable!("every step sends a unit"),
            })
            .collect();
        let expected = [
            WaveSource::Borg(id("b")),
            WaveSource::Borg(id("e")),
            WaveSource::Group(id("unknown")),
        ];
        assert_eq!(sources, expected);
    }
}
