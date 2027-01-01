use capsule_script::engine::portable_engine;
use capsule_script::run::RepeatedScript;
use glam::Vec3;
use rhai::{Dynamic, Engine, EvalAltResult, INT, Scope};

use super::{
    AssignmentSubject, Expression, ScriptError, ScriptField, ScriptPlace, ScriptUnit, Stage, functions,
    tracks, vectors,
};
use crate::battle::{Bystander, PROJECTILE_FIELDS, Projectile};
use crate::input::{COMMAND_FIELDS, UnitCommand, UnitInput};
use crate::unit::{Aimable, UnitState, unit_fields};

/// Names every expression can use.
pub(super) const UNIT: &str = "unit";
pub(super) const INPUT: &str = "input";
pub(super) const COMMAND: &str = "command";
pub(super) const BORG: &str = "borg";
pub(super) const RULES: &str = "rules";
pub(super) const MEMORY: &str = "memory";
/// Names the expressions of a projectile can use too.
pub(super) const PROJECTILE: &str = "projectile";
pub(super) const OWN: &str = "own";
pub(super) const STAGE: &str = "stage";

/// Compiles and runs the scripts.
#[derive(Debug)]
pub struct ScriptEngine {
    pub(super) engine: Engine,
    pub(crate) native_updates: bool,
    pub(crate) native_transitions: bool,
    pub(super) native_hits: bool,
}

impl ScriptEngine {
    /// An engine with the functions of the game.
    #[must_use]
    pub fn new() -> Self {
        let mut engine = portable_engine();
        functions::register(&mut engine);
        tracks::register(&mut engine);
        vectors::register(&mut engine);
        engine
            .register_type_with_name::<UnitState>("Unit")
            .register_fn("along_joint", |unit: &mut UnitState, slot: INT, way: Vec3| {
                unit.along_joint(slot, way)
            })
            .register_fn("random", |unit: &mut UnitState, count: INT| {
                unit.luck.number(count)
            })
            .register_type_with_name::<UnitInput>("Input")
            .register_get("moves", |input: &mut UnitInput| input.moves)
            .register_get("moves_anew", |input: &mut UnitInput| input.moves_anew())
            .register_get("heading", |input: &mut UnitInput| input.heading.degrees())
            .register_get("view", |input: &mut UnitInput| input.view.degrees())
            .register_get("side", |input: &mut UnitInput| input.side)
            .register_get("ahead", |input: &mut UnitInput| input.ahead)
            .register_get("jump", |input: &mut UnitInput| input.jump)
            .register_get("jump_pressed", |input: &mut UnitInput| input.jump_pressed)
            .register_get("jump_asked", |input: &mut UnitInput| input.jump_asked)
            .register_get("attack", |input: &mut UnitInput| input.attack)
            .register_get("attack_pressed", |input: &mut UnitInput| input.attack_pressed)
            .register_get("special", |input: &mut UnitInput| input.special)
            .register_get("special_pressed", |input: &mut UnitInput| input.special_pressed)
            .register_get("burst", |input: &mut UnitInput| input.burst)
            .register_get("burst_pressed", |input: &mut UnitInput| input.burst_pressed)
            .register_get("exchange", |input: &mut UnitInput| input.exchange)
            .register_get("presses", |input: &mut UnitInput| INT::from(input.presses))
            .register_get("push_side", |input: &mut UnitInput| input.push.x)
            .register_get("push_ahead", |input: &mut UnitInput| input.push.y)
            .register_get("push_heading", |input: &mut UnitInput| {
                input.push_heading().degrees()
            })
            .register_type_with_name::<UnitCommand>("Command")
            .register_type_with_name::<Projectile>("Projectile")
            .register_fn("random", |projectile: &mut Projectile, count: INT| {
                projectile.random(count)
            })
            .register_fn("at_home", |projectile: &mut Projectile, place: Vec3| {
                projectile.at_home(place)
            })
            .register_fn("in_home", |projectile: &mut Projectile, place: Vec3| {
                projectile.in_home(place)
            })
            .register_fn("along_home", |projectile: &mut Projectile, way: Vec3| {
                projectile.along_home(way)
            })
            .register_fn(
                "obstacle_between",
                |projectile: &mut Projectile, from: Vec3, to: Vec3| projectile.obstacle_between(from, to),
            );
        register_fields::<UnitState, UnitState>(&mut engine, unit_fields());
        register_fields::<UnitCommand, UnitCommand>(&mut engine, COMMAND_FIELDS);
        register_fields::<Projectile, Projectile>(&mut engine, PROJECTILE_FIELDS);
        Aimable::register(&mut engine);
        ScriptUnit::register(&mut engine);
        Bystander::register(&mut engine);
        Stage::register(&mut engine);
        Self {
            engine,
            native_updates: false,
            native_transitions: false,
            native_hits: false,
        }
    }

    /// Compiles an expression that changes a subject.
    pub(crate) fn expression(
        &self,
        text: &str,
        place: ScriptPlace,
        subject: AssignmentSubject,
    ) -> Result<Expression, ScriptError> {
        let mut scope = Scope::new();
        for name in subject.names() {
            scope.push_dynamic(name, Dynamic::UNIT);
        }
        match self.engine.compile_with_scope(&scope, text) {
            Ok(script) => Ok(Expression {
                script: RepeatedScript::new(script),
                place,
            }),
            Err(source) => Err(ScriptError::InvalidExpression { place, source }),
        }
    }
}

impl Default for ScriptEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// Lets the scripts read the fields of a value in a type that contains one.
pub(crate) fn register_read_fields<Holder, Value>(
    engine: &mut Engine,
    fields: impl IntoIterator<Item = &'static ScriptField<Value>>,
) where
    Holder: AsRef<Value> + Clone + Send + Sync + 'static,
    Value: 'static,
{
    for field in fields {
        engine.register_get(field.name, |holder: &mut Holder| (field.read)((*holder).as_ref()));
    }
}

/// Lets the scripts use the fields of a value in a type that contains one.
pub(crate) fn register_fields<Holder, Value>(
    engine: &mut Engine,
    fields: impl IntoIterator<Item = &'static ScriptField<Value>> + Clone,
) where
    Holder: AsRef<Value> + AsMut<Value> + Clone + Send + Sync + 'static,
    Value: 'static,
{
    register_read_fields::<Holder, Value>(engine, fields.clone());
    for field in fields {
        if let Some(write) = field.write {
            engine.register_set(field.name, move |holder: &mut Holder, value: Dynamic| {
                let actual = value.type_name();
                write(holder.as_mut(), value).map_err(|expected| {
                    Box::new(EvalAltResult::ErrorMismatchDataType(
                        expected.to_owned(),
                        actual.to_owned(),
                        rhai::Position::NONE,
                    ))
                })
            });
        }
    }
}
