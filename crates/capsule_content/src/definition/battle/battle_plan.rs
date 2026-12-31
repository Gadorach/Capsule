use serde::{Deserialize, Serialize};

use super::{BattleEnding, ColourDraw, TeamPlan, WaveAct, WaveSource};
use crate::definition::common::DefinitionId;

/// A battle: where it is, who fights and what ends it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BattlePlan {
    /// The mission of the campaign it belongs to, or nothing for a battle of another mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mission: Option<DefinitionId>,
    /// Where the battle is.
    pub stage: DefinitionId,
    /// Number of the list of obstacles of the stage, or nothing for none of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obstacles: Option<usize>,
    /// Rules of the battle, or nothing for the usual ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rules: Option<DefinitionId>,
    /// Number of the music.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music: Option<u32>,
    /// Number of the text that tells how to win.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective: Option<u32>,
    /// Whether the commanders speak for their borgs, whose voice is heard otherwise.
    #[serde(default)]
    pub commanders_speak: bool,
    /// What ends the battle.
    #[serde(default)]
    pub ending: BattleEnding,
    /// Colours of the units that come during the battle, the first draw that succeeds being the only one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wave_colours: Vec<ColourDraw>,
    /// The teams, the one of the player coming first.
    pub teams: Vec<TeamPlan>,
}

impl BattlePlan {
    /// The borgs it names, which are not those of its groups.
    pub fn borgs(&self) -> impl Iterator<Item = &DefinitionId> {
        let commanders = self.teams.iter().flat_map(|team| &team.commanders);
        let squads = commanders.flat_map(|commander| &commander.squad);
        let borgs = self.acts().filter_map(|act| match act {
            WaveAct::Send(unit) => match &unit.source {
                WaveSource::Borg(borg) => Some(borg),
                WaveSource::Group(_) => None,
            },
            WaveAct::Watch { borg, .. } => Some(borg),
            _ => None,
        });
        squads.map(|member| &member.borg).chain(borgs)
    }

    /// The groups it draws borgs from.
    pub fn groups(&self) -> impl Iterator<Item = &DefinitionId> {
        self.acts().filter_map(|act| match act {
            WaveAct::Send(unit) => match &unit.source {
                WaveSource::Group(group) => Some(group),
                WaveSource::Borg(_) => None,
            },
            _ => None,
        })
    }

    fn acts(&self) -> impl Iterator<Item = &WaveAct> {
        let steps = self.teams.iter().flat_map(|team| team.waves.iter().flatten());
        steps.map(|step| &step.act)
    }
}
