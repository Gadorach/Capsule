use std::collections::BTreeMap;
use std::iter;

use capsule_content::definition::battle::{
    BattleEnding, BattlePlan, CommanderPlan, Facing, Place, SquadMember, StartPlan, TeamPlan,
};
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{DefinitionKind, RulesDefinition};
use capsule_content::library::ContentLibrary;
use capsule_simulation::battle::Formation;
use serde::{Deserialize, Serialize};

use super::{BattleOrder, BattleViewError};

/// Team of the player.
pub const PLAYER_TEAM: usize = 0;
/// Team of the opponents.
pub const OPPONENT_TEAM: usize = 1;

/// A borg that takes part in a battle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitChoice {
    /// The borg.
    pub borg: DefinitionId,
    /// Colour, or nothing for the usual one of the borg.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    /// Level, from 0.
    #[serde(default)]
    pub level: i32,
    /// Its team.
    #[serde(default)]
    pub team: usize,
}

impl UnitChoice {
    /// A borg in its usual colour.
    pub const fn new(borg: DefinitionId, team: usize) -> Self {
        Self {
            borg,
            colour: None,
            level: 0,
            team,
        }
    }

    /// The same choice without what the content no longer has.
    pub fn known(mut self, library: &ContentLibrary) -> Option<Self> {
        let borg = library.borgs.get(&self.borg)?;
        self.colour = self.colour.filter(|colour| borg.appearances.contains_key(colour));
        Some(self)
    }

    /// Its place in a squad.
    fn member(&self) -> SquadMember {
        SquadMember {
            borg: self.borg.clone(),
            colour: self.colour.clone(),
            level: Some(self.level),
            health: None,
        }
    }
}

/// What a battle is made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BattleSetup {
    /// The units, the player's first.
    pub units: Vec<UnitChoice>,
    /// Borgs the player keeps in reserve, in the order they come.
    pub reserve: Vec<UnitChoice>,
    /// Place of the battle.
    pub stage: DefinitionId,
    /// Rules of the battle.
    pub rules: DefinitionId,
    /// How the camera follows the player.
    pub camera: DefinitionId,
    /// How the machine plays the units the player does not control.
    pub mind: DefinitionId,
    /// Whether the machine also plays the unit of the player.
    pub is_watched: bool,
}

impl BattleSetup {
    /// The first two borgs on the first stage.
    ///
    /// # Errors
    /// Fails when the content lacks something a battle needs.
    pub fn first(library: &ContentLibrary) -> Result<Self, BattleViewError> {
        let player = first(&library.borgs, DefinitionKind::Borg)?;
        Ok(Self {
            units: vec![UnitChoice::new(player, PLAYER_TEAM), Self::new_opponent(library)?],
            reserve: Vec::new(),
            stage: first(&library.stages, DefinitionKind::Stage)?,
            rules: first(&library.rules, DefinitionKind::Rules)?,
            camera: first(&library.cameras, DefinitionKind::Camera)?,
            mind: first(&library.minds, DefinitionKind::Mind)?,
            is_watched: false,
        })
    }

    /// The battle itself: every unit comes back as long as its team has energy.
    pub fn order(&self, rules: &RulesDefinition, seed: u64) -> BattleOrder {
        let numbers: Vec<usize> = self.units.iter().map(|unit| unit.team).collect();
        let formation = Formation {
            distance: rules.start_distance,
            spacing: rules.start_spacing,
        };
        let mut teams: Vec<TeamPlan> = (0..=numbers.iter().copied().max().unwrap_or_default())
            .map(|_| TeamPlan {
                has_energy: true,
                energy: Some(rules.force.energy),
                ..TeamPlan::default()
            })
            .collect();
        for (index, (unit, place)) in self.units.iter().zip(formation.places(&numbers)).enumerate() {
            let is_player = index == 0;
            let reserve = if is_player { self.reserve.as_slice() } else { &[] };
            teams[unit.team].commanders.push(CommanderPlan {
                is_player,
                skill: rules.force.machine_skill,
                squad: iter::once(unit).chain(reserve).map(UnitChoice::member).collect(),
                repeats: true,
                start: StartPlan {
                    place: Place::At(place.position.to_array()),
                    facing: Facing::Angle(place.facing.degrees()),
                    ..StartPlan::default()
                },
                ..CommanderPlan::default()
            });
        }
        BattleOrder {
            plan: BattlePlan {
                mission: None,
                stage: self.stage.clone(),
                obstacles: None,
                rules: Some(self.rules.clone()),
                music: None,
                objective: None,
                commanders_speak: false,
                ending: BattleEnding::default(),
                wave_colours: Vec::new(),
                teams,
            },
            rules: self.rules.clone(),
            camera: self.camera.clone(),
            mind: self.mind.clone(),
            is_watched: self.is_watched,
            seed,
            own_port: None,
        }
    }

    /// An opponent to begin with.
    ///
    /// # Errors
    /// Fails when the content has no borg.
    pub fn new_opponent(library: &ContentLibrary) -> Result<UnitChoice, BattleViewError> {
        let second = library.borgs.keys().nth(1).cloned();
        let borg = second.map_or_else(|| first(&library.borgs, DefinitionKind::Borg), Ok)?;
        Ok(UnitChoice::new(borg, OPPONENT_TEAM))
    }

    /// Adds a unit after the others of its team.
    pub fn add(&mut self, unit: UnitChoice) {
        self.units.push(unit);
        self.units.sort_by_key(|unit| unit.team);
    }

    /// Replaces the units of a team.
    pub fn set_team(&mut self, team: usize, units: impl IntoIterator<Item = UnitChoice>) {
        self.units.retain(|unit| unit.team != team);
        self.units
            .extend(units.into_iter().map(|unit| UnitChoice { team, ..unit }));
        self.units.sort_by_key(|unit| unit.team);
    }
}

fn first<T>(
    definitions: &BTreeMap<DefinitionId, T>,
    kind: DefinitionKind,
) -> Result<DefinitionId, BattleViewError> {
    definitions
        .keys()
        .next()
        .cloned()
        .ok_or(BattleViewError::NothingToChoose { kind })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_team_of_the_player_stays_first() {
        let unit = |borg: &str, team| UnitChoice::new(borg.parse().expect("an identifier"), team);
        let id = || "any".parse::<DefinitionId>().expect("an identifier");
        let mut setup = BattleSetup {
            units: vec![unit("a", PLAYER_TEAM), unit("b", OPPONENT_TEAM)],
            reserve: Vec::new(),
            stage: id(),
            rules: id(),
            camera: id(),
            mind: id(),
            is_watched: false,
        };
        setup.set_team(PLAYER_TEAM, [unit("c", OPPONENT_TEAM)]);
        assert_eq!(setup.units, [unit("c", PLAYER_TEAM), unit("b", OPPONENT_TEAM)]);
        setup.set_team(OPPONENT_TEAM, []);
        assert_eq!(setup.units, [unit("c", PLAYER_TEAM)]);
    }
}
