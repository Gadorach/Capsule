use std::fmt::{self, Formatter};
use std::sync::Arc;

use capsule_script::run::{RepeatedScript, RunState};
use rhai::{Dynamic, EvalAltResult, Map, Scope};

use super::script_engine::{BORG, COMMAND, INPUT, MEMORY, OWN, PROJECTILE, RULES, STAGE, UNIT};
use super::state_value::write_map;
use super::{ScriptEngine, Stage};
use crate::battle::Projectile;
use crate::input::{UnitCommand, UnitInput};
use crate::unit::{UnitProfile, UnitState};

/// The values the expressions of a unit can read.
///
/// They are constants for the expressions, which therefore cannot replace them by values of another type.
#[derive(Clone)]
pub(crate) struct UnitScope {
    scope: Scope<'static>,
    state: RunState,
    pub(super) stages: super::planned::Copies,
    // Private to this squad slot. These read-only constants have no
    // gameplay state and must not share Rhai locks with another fighter.
    forms: Vec<(Arc<UnitProfile>, Dynamic)>,
}

impl fmt::Debug for UnitScope {
    /// Writes what changes, all of it.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self { scope, .. } = self;
        let values = scope.iter_raw().map(|(name, _, value)| (name, value));
        write_map(
            values.filter(|(name, _)| ![BORG, RULES].contains(name)),
            formatter,
        )
    }
}

impl UnitScope {
    /// The values of a new unit.
    pub(crate) fn new(engine: &ScriptEngine, unit: UnitState, borg: Dynamic, rules: Dynamic) -> Self {
        let mut scope = Scope::new();
        scope
            .push_constant(UNIT, unit)
            .push_constant(INPUT, UnitInput::default())
            .push_constant(COMMAND, UnitCommand::default())
            .push_constant(MEMORY, Map::new())
            .push_constant_dynamic(RULES, rules)
            .push_constant_dynamic(BORG, borg);
        Self {
            scope,
            state: RunState::new(&engine.engine),
            stages: Default::default(),
            forms: Vec::new(),
        }
    }

    /// Runs a script, whose variables disappear afterwards.
    pub(super) fn evaluate(
        &mut self,
        engine: &ScriptEngine,
        script: &RepeatedScript,
    ) -> Result<Dynamic, Box<EvalAltResult>> {
        self.state.run(&engine.engine, &mut self.scope, script)
    }

    /// The unit.
    pub(crate) fn unit(&self) -> &UnitState {
        self.scope
            .get_value_ref(UNIT)
            .expect("no script can replace a constant")
    }

    /// The unit.
    pub(crate) fn unit_mut(&mut self) -> &mut UnitState {
        self.scope
            .get_value_mut(UNIT)
            .expect("no script can replace a constant")
    }

    /// What the unit is asked to do.
    pub(crate) fn input(&self) -> &UnitInput {
        self.scope
            .get_value_ref(INPUT)
            .expect("no script can replace a constant")
    }

    /// What the unit is asked to do.
    pub(crate) fn input_mut(&mut self) -> &mut UnitInput {
        self.scope
            .get_value_mut(INPUT)
            .expect("no script can replace a constant")
    }

    /// The controls the unit follows.
    pub(crate) fn command_mut(&mut self) -> &mut UnitCommand {
        self.scope
            .get_value_mut(COMMAND)
            .expect("no script can replace a constant")
    }

    /// Free values the scripts keep from one tick to the next.
    pub(crate) fn memory(&self) -> &Map {
        self.scope
            .get_value_ref(MEMORY)
            .expect("no script can replace a constant")
    }

    /// Free values the scripts keep from one tick to the next.
    pub(crate) fn memory_mut(&mut self) -> &mut Map {
        // Modification scripts may replace any or all of the map.
        self.stages = Default::default();
        self.values_mut()
    }

    fn values_mut(&mut self) -> &mut Map {
        self.scope
            .get_value_mut(MEMORY)
            .expect("no script can replace a constant")
    }

    /// Keeps a value for the next scripts.
    pub(crate) fn remember(&mut self, name: &str, value: Dynamic) {
        // Long names exceed the inline capacity of Rhai keys on 32-bit
        // targets. Most assignments replace an existing value every tick.
        self.stages.invalidate(name);
        let memory = self.values_mut();
        if let Some(slot) = memory.get_mut(name) {
            *slot = value;
        } else {
            memory.insert(name.into(), value);
        }
    }

    /// Lets the expressions change something the unit has shot, and the values it keeps, until it is taken back.
    pub(crate) fn lend(&mut self, projectile: Projectile, own: Map, stage: Stage) {
        self.scope
            .push_constant(PROJECTILE, projectile)
            .push_constant(OWN, own)
            .push_constant(STAGE, stage);
    }

    /// Takes back what has been lent, and the values it keeps.
    pub(crate) fn take_back(&mut self) -> (Projectile, Map) {
        let _ = self.scope.remove::<Stage>(STAGE);
        let own = self.scope.remove(OWN).expect("something has been lent");
        let projectile = self.scope.remove(PROJECTILE);
        (projectile.expect("something has been lent"), own)
    }

    /// What has been lent.
    pub(crate) fn projectile(&self) -> &Projectile {
        self.scope
            .get_value_ref(PROJECTILE)
            .expect("something has been lent")
    }

    /// What has been lent.
    pub(crate) fn projectile_mut(&mut self) -> &mut Projectile {
        self.scope
            .get_value_mut(PROJECTILE)
            .expect("something has been lent")
    }

    /// The same stage the projectile's expressions query.
    pub(crate) fn stage(&self) -> &Stage {
        self.scope.get_value_ref(STAGE).expect("something has been lent")
    }

    /// The values that what has been lent keeps.
    pub(crate) fn own(&self) -> &Map {
        self.scope.get_value_ref(OWN).expect("something has been lent")
    }

    /// The values that what has been lent keeps.
    pub(crate) fn own_mut(&mut self) -> &mut Map {
        self.scope.get_value_mut(OWN).expect("something has been lent")
    }

    pub(crate) fn prepared_forms(&self) -> impl Iterator<Item = &Arc<UnitProfile>> {
        self.forms.iter().map(|(profile, _)| profile)
    }

    pub(crate) fn prepared_form(&self, profile: &Arc<UnitProfile>) -> Option<Dynamic> {
        self.forms
            .iter()
            .find(|(p, _)| Arc::ptr_eq(p, profile))
            .map(|(_, value)| value.clone())
    }

    pub(crate) fn prepare_form(&mut self, profile: &Arc<UnitProfile>, current: &Arc<UnitProfile>) {
        if !self.prepared_forms().any(|p| Arc::ptr_eq(profile, p)) {
            let value = if Arc::ptr_eq(profile, current) {
                self.borg()
            } else {
                profile.own_script_value()
            };
            self.forms.push((profile.clone(), value));
        }
    }

    pub(crate) fn inherit_forms(&mut self, previous: &mut Self) {
        self.forms = std::mem::take(&mut previous.forms);
    }

    /// Replaces the borg of the unit.
    pub(crate) fn set_borg(&mut self, borg: Dynamic) {
        self.stages = Default::default();
        // remove::<Dynamic> flattens the shared value, copying the entire
        // outgoing profile just to discard it. Keep BORG on top between
        // expressions so pop can release the reference directly.
        if self
            .scope
            .iter_raw()
            .next()
            .is_some_and(|(name, _, _)| name == BORG)
        {
            self.scope.pop();
        } else {
            let _ = self.scope.remove::<Dynamic>(BORG);
        }
        self.scope.push_constant_dynamic(BORG, borg);
    }

    /// The borg of the unit.
    pub(crate) fn borg(&self) -> Dynamic {
        self.scope.get(BORG).cloned().unwrap_or_default()
    }

    /// Borrow the current form's constants without copying its script maps.
    pub(super) fn borg_value(&self) -> Option<&Dynamic> {
        self.scope.get(BORG)
    }

    /// The rules of the battle.
    pub(crate) fn rules(&self) -> Dynamic {
        self.scope.get(RULES).cloned().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::DefinitionKind;
    use capsule_content::layer::DefinitionKey;

    use super::*;
    use crate::script::{AssignmentSubject, ScriptPlace};

    fn borg(weight: i64) -> Dynamic {
        let borg = Map::from([("weight".into(), weight.into())]);
        Dynamic::from_map(borg).into_read_only().into_shared()
    }

    #[test]
    fn the_expressions_read_the_borg_the_unit_has_become() {
        let engine = ScriptEngine::new();
        let place = ScriptPlace {
            definition: DefinitionKey {
                kind: DefinitionKind::Action,
                id: "test".parse().expect("a valid name"),
            },
            field: String::new(),
        };
        let sum = engine.expression("borg.weight + memory.more", place, AssignmentSubject::Unit);
        let sum = sum.expect("a valid expression");
        let sum = |unit: &mut UnitScope| sum.evaluate(&engine, unit).expect("no failure").as_int();
        let mut unit = UnitScope::new(&engine, UnitState::default(), borg(4), Dynamic::UNIT);
        unit.remember("more", Dynamic::from_int(1));
        assert_eq!(sum(&mut unit), Ok(5));
        unit.set_borg(borg(7));
        assert_eq!(sum(&mut unit), Ok(8));
    }
}
