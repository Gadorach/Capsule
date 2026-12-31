use capsule_content::definition::battle::{BattlePlan, TeamPlan};
use capsule_content::definition::common::DefinitionId;

/// Where a battle is and who leads the borgs, as its plan says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleCast {
    /// The place.
    pub stage: DefinitionId,
    /// The mission of the campaign, if it is one.
    pub mission: Option<DefinitionId>,
    /// How many players fight.
    pub players: usize,
    /// The commanders of the machine on the side of the player.
    pub allies: Vec<DefinitionId>,
    /// Those of the machine on the other sides.
    pub opponents: Vec<DefinitionId>,
}

impl BattleCast {
    /// The cast of a plan, whose first team is the one of the player.
    pub fn of(plan: &BattlePlan) -> Self {
        let (own, others) = plan.teams.split_at(plan.teams.len().min(1));
        let commanders = plan.teams.iter().flat_map(|team| &team.commanders);
        Self {
            stage: plan.stage.clone(),
            mission: plan.mission.clone(),
            players: commanders.filter(|commander| commander.is_player).count(),
            allies: machines(own),
            opponents: machines(others),
        }
    }
}

/// The commanders of the machine who are somebody.
fn machines(teams: &[TeamPlan]) -> Vec<DefinitionId> {
    let commanders = teams.iter().flat_map(|team| &team.commanders);
    let machines = commanders.filter(|commander| !commander.is_player);
    machines
        .filter_map(|commander| commander.commander.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_players_are_counted_and_the_machines_named() {
        let plan: BattlePlan = toml::from_str(
            r#"
                mission = "mission_057"
                stage = "st00"

                [[teams]]
                commanders = [{ is_player = true }, { is_player = true, commander = "commander_02" }, { commander = "commander_01" }]

                [[teams]]
                commanders = [{ commander = "commander_07" }, {}]
            "#,
        )
        .expect("a valid plan");
        let id = |name: &str| name.parse::<DefinitionId>().expect("a valid name");
        assert_eq!(
            BattleCast::of(&plan),
            BattleCast {
                stage: id("st00"),
                mission: Some(id("mission_057")),
                players: 2,
                allies: vec![id("commander_01")],
                opponents: vec![id("commander_07")],
            }
        );
    }
}
