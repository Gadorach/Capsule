use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};
use serde::Deserialize;

use super::RulesBindings;
use crate::definition::damage::{DamageCurves, DamageDefinition};

const NUMBER_SIZE: u32 = 4;
const POINTER_SIZE: u32 = 4;

/// Addresses of what changes the damage of the hits, by who leads each side of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DamageTables {
    /// The units of the players.
    pub players: DamageCurveTables,
    /// The units of the machine.
    pub machine: DamageCurveTables,
}

/// Addresses of the curves of the units a kind of player leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DamageCurveTables {
    /// The curve of what they give by handicap.
    pub attack_handicap: Address,
    /// The list of the curves of what they give by hit points lost.
    pub attack_health: Address,
    /// The list of the curves of what they give by energy lost.
    pub attack_energy: Address,
    /// The list of the curves of what they take by handicap.
    pub defence_handicap: Address,
    /// The list of the curves of what they take by hit points lost.
    pub defence_health: Address,
    /// The list of the curves of what they take by energy lost.
    pub defence_energy: Address,
}

impl DamageTables {
    /// Reads every curve.
    pub(super) fn read(
        &self,
        executable: &DolExecutable,
        bindings: &RulesBindings,
    ) -> Result<DamageDefinition, DolExecutableError> {
        Ok(DamageDefinition {
            players: self.players.read(executable, bindings)?,
            machine: self.machine.read(executable, bindings)?,
        })
    }
}

impl DamageCurveTables {
    fn read(
        &self,
        executable: &DolExecutable,
        bindings: &RulesBindings,
    ) -> Result<DamageCurves, DolExecutableError> {
        let curve = |start: Address| {
            (0..bindings.damage_steps)
                .map(|step| executable.f32(start.offset(step * NUMBER_SIZE)))
                .collect::<Result<Vec<_>, _>>()
        };
        let curves = |list: Address| {
            (0..bindings.damage_curves)
                .map(|position| {
                    let start = executable.u32(list.offset(position * POINTER_SIZE))?;
                    curve(Address(start))
                })
                .collect::<Result<Vec<_>, _>>()
        };
        Ok(DamageCurves {
            attack_handicap: curve(self.attack_handicap)?,
            attack_health: curves(self.attack_health)?,
            attack_energy: curves(self.attack_energy)?,
            defence_handicap: curves(self.defence_handicap)?,
            defence_health: curves(self.defence_health)?,
            defence_energy: curves(self.defence_energy)?,
        })
    }
}
