use std::collections::BTreeMap;

use capsule_content::definition::borg::combat::{AttackRanges, Reload, WeaponDefinition};
use capsule_content::definition::common::DefinitionId;
use capsule_simulation::battle::{Battle, BattleUnit, UnitSpawn};
use capsule_simulation::unit::UnitId;
use rhai::Map;
use serde::Serialize;

use super::{BorgReport, ThingReport};

/// Name of what the rules keep of the charge of each weapon, then of the part of it that is gathered.
const CHARGES: &str = "charges";
const GATHERED: &str = "gathered";
/// Name of what the rules keep of the attacks a unit makes together with the one it is a part of.
const FIRES_TOGETHER: &str = "fires_together";

/// A unit, as a screen over the battle knows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UnitReport {
    /// Its borg.
    pub borg: DefinitionId,
    /// The borg its own one is a form of, or its own one again, which is the one of the two that has a place in the lists.
    pub base_borg: DefinitionId,
    /// What its defeat counts as, whatever it has turned into.
    pub first_borg: BorgReport,
    /// Colour of its borg.
    pub colour: String,
    /// Its level, from 0.
    pub level: i32,
    /// Its team.
    pub team: usize,
    /// Who leads it, if it is known.
    pub commander: Option<DefinitionId>,
    /// Whether a player leads it.
    pub is_player: bool,
    /// Whether it is in the battle.
    pub is_there: bool,
    /// Whether it has no hit points left.
    pub is_defeated: bool,
    /// Whether its last borg has been defeated, even when the last resort goes on in its place.
    pub is_out: bool,
    /// Energy its team loses with it.
    pub cost: f32,
    /// Hit points left.
    pub health: f32,
    /// Hit points it starts with.
    pub maximum_health: f32,
    /// Whether it is still appearing.
    pub is_arriving: bool,
    /// Whether nothing can hit it.
    pub is_safe: bool,
    /// What quick moves and flying consume.
    pub gauge: f32,
    /// What they consume when nothing has been used.
    pub maximum_gauge: i32,
    /// Jumps made since it left the ground.
    pub air_jumps: i64,
    /// Jumps it can make before it lands.
    pub maximum_air_jumps: u32,
    /// Whether its quick moves go on until the gauge is empty.
    pub boosts_until_empty: bool,
    /// Stance of what its body does.
    pub stance: String,
    /// Ticks left of what lasts on it, by name.
    pub conditions: BTreeMap<String, u32>,
    /// What it can still shoot, by the name its borg gives it.
    pub ammunition: BTreeMap<String, AmmunitionReport>,
    /// What its attack buttons do, by name.
    pub weapons: BTreeMap<String, WeaponReport>,
    /// Position in the list of the unit it aims at.
    pub target: Option<usize>,
    /// Positions in the list of those who aim at it, of any team, as long as they fight.
    pub aimed_by: Vec<usize>,
    /// Positions among what flies of what was shot at it.
    pub shot_by: Vec<usize>,
    /// What it aims at when it is something that a unit has shot.
    pub thing: Option<ThingReport>,
    /// Position in the list of the one whose hits are also its own, while the two attack together.
    pub strikes_with: Option<usize>,
    /// Whether it does something for the allies it aims at.
    pub helps_allies: bool,
    /// Distance of what it aims at.
    pub target_gap: Option<f32>,
    /// Distances to its target at which it attacks in a way or another.
    pub ranges: AttackRanges,
    /// Where it stands in the battle.
    pub position: [f32; 3],
    /// Place of its body in the battle.
    pub place: [f32; 3],
    /// Direction it looks at, in degrees.
    pub facing: f32,
    /// The borgs that can come after it, in order.
    pub waiting: Vec<DefinitionId>,
    /// Position among them of the one its player can call, if there is one.
    pub chosen: Option<usize>,
    /// Positions in its squad of the borgs that have fought.
    pub fought: Vec<usize>,
    /// Hit points that the borgs of its squad have left, in order, those that have lost none having nothing.
    pub squad_health: Vec<Option<f32>>,
}

/// What a unit can still shoot.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AmmunitionReport {
    /// Shots left.
    pub count: u32,
    /// Shots it can hold.
    pub maximum: u32,
    /// How the shots come back.
    pub reloads: Reload,
    /// Share of the current reload that is done, from 0 to 1.
    pub reload: f32,
}

/// What an attack button does.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WeaponReport {
    /// Whether it does something.
    pub is_usable: bool,
    /// How much of its strong attack is gathered, from 0 to 1, or nothing when it has none.
    pub charge: Option<f32>,
}

impl UnitReport {
    /// Reads a unit of a battle.
    pub(super) fn new(battle: &Battle, id: UnitId, unit: &BattleUnit) -> Self {
        let (spawn, state) = (unit.spawn(), unit.state());
        let borg = &unit.profile().borg;
        let ammunition = state.ammunition.iter().map(|(name, state)| {
            let definition = state.definition;
            let report = AmmunitionReport {
                count: state.count,
                maximum: definition.maximum,
                reloads: definition.reload,
                reload: state.reload_ticks / definition.reload_ticks.max(1) as f32,
            };
            (name.clone(), report)
        });
        let weapons = borg.weapons.iter().map(|(name, weapon)| {
            let report = WeaponReport {
                is_usable: weapon.is_usable,
                charge: charge_of(unit, name, weapon),
            };
            (name.clone(), report)
        });
        let conditions = state.conditions.iter();
        let conditions = conditions.map(|(name, condition)| (name.to_string(), condition.ticks));
        Self {
            borg: unit.profile().id.clone(),
            base_borg: unit.profile().base_id().clone(),
            first_borg: unit.first_borg().into(),
            colour: spawn.colour.clone(),
            level: spawn.level,
            team: spawn.team,
            commander: spawn.commander.clone(),
            is_player: spawn.mind.is_none(),
            is_there: !state.is_gone,
            is_defeated: state.is_defeated,
            is_out: battle.is_spent(id),
            cost: unit.cost(),
            health: state.health,
            maximum_health: state.maximum_health,
            is_arriving: state.arrival.is_some(),
            is_safe: state.is_safe(),
            gauge: state.gauge,
            maximum_gauge: borg.movement.gauge.maximum,
            air_jumps: state.air_jumps,
            maximum_air_jumps: borg.movement.air_jump.maximum,
            boosts_until_empty: borg.movement.boost.until_empty,
            stance: state.body.stance.to_string(),
            conditions: conditions.collect(),
            ammunition: ammunition.collect(),
            weapons: weapons.collect(),
            target: state
                .target
                .and_then(|target| target.as_unit())
                .map(UnitId::index),
            // They are known once every unit has been read.
            aimed_by: Vec::new(),
            shot_by: Vec::new(),
            thing: battle.thing_aimed_at(id).map(ThingReport::from),
            strikes_with: battle
                .leader(id)
                .filter(|_| fires_together(unit))
                .map(UnitId::index),
            helps_allies: borg.helps_allies,
            target_gap: state.target.map(|target| target.point.distance(target.origin)),
            ranges: state.ranges,
            position: state.position.to_array(),
            place: unit.target_point().to_array(),
            facing: state.facing.degrees(),
            waiting: battle.waiting(id).map(borg_of).collect(),
            chosen: battle.chosen(id),
            fought: battle.fought(id).collect(),
            squad_health: battle.squad_health(id),
        }
    }
}

/// How much of its charge a weapon has gathered, or nothing when it has none.
fn charge_of(unit: &BattleUnit, name: &str, weapon: &WeaponDefinition) -> Option<f32> {
    let full = weapon.charge?;
    let charges = unit.memory(CHARGES)?.as_map_ref().ok()?;
    let charge = charges.get(name)?.read_lock::<Map>()?;
    Some(charge.get(GATHERED)?.as_float().ok()? / full)
}

fn fires_together(unit: &BattleUnit) -> bool {
    let memory = unit.memory(FIRES_TOGETHER);
    memory.is_some_and(|fires| fires.as_bool() == Ok(true))
}

fn borg_of(spawn: &UnitSpawn) -> DefinitionId {
    spawn.profile.id.clone()
}
