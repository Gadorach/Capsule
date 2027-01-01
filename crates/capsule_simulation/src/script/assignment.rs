use super::field_writer::FieldWriter;
use super::script_engine::{MEMORY, OWN, UNIT};
use super::{
    AssignmentSource, AssignmentSubject, Expression, ScriptEngine, ScriptError, ScriptField, UnitScope,
};
use crate::battle::{PROJECTILE_FIELDS, Projectile};
use crate::unit::{UnitState, unit_fields};

/// What receives the value of an expression.
#[derive(Debug, Clone)]
enum Target {
    /// A field of the unit.
    Unit(FieldWriter<UnitState>),
    /// A field of something the unit has shot.
    Projectile(FieldWriter<Projectile>),
    /// A value kept in the memory of the unit.
    Memory(String),
    /// A value kept by something the unit has shot.
    Own(String),
}

impl Target {
    fn find(subject: AssignmentSubject, name: &str) -> Option<Self> {
        match name.split_once('.') {
            Some((MEMORY, name)) if !name.is_empty() => Some(Self::Memory(name.to_owned())),
            Some((OWN, name)) if subject == AssignmentSubject::Projectile && !name.is_empty() => {
                Some(Self::Own(name.to_owned()))
            }
            Some((UNIT, name)) if subject == AssignmentSubject::Projectile => Self::unit(name),
            Some(_) => None,
            None => match subject {
                AssignmentSubject::Unit => Self::unit(name),
                AssignmentSubject::Projectile => ScriptField::find(PROJECTILE_FIELDS, name)?
                    .writer()
                    .map(Self::Projectile),
            },
        }
    }

    fn unit(name: &str) -> Option<Self> {
        ScriptField::find(unit_fields(), name)?.writer().map(Self::Unit)
    }
}

/// An expression, and what receives its value.
#[derive(Clone)]
pub(super) struct Assignment {
    target: Target,
    expression: Expression,
    planned: Option<super::planned::Read>,
}

// Compiled routines are included in battle digests. A local evaluator and
// its function address are not part of a fighter's simulation state.
impl std::fmt::Debug for Assignment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Assignment")
            .field("target", &self.target)
            .field("expression", &self.expression)
            .finish()
    }
}

impl Assignment {
    pub(super) fn field(&self) -> &str {
        &self.expression.place.field
    }

    /// Compiles the text of an assignment.
    pub(super) fn compile(
        engine: &ScriptEngine,
        source: &AssignmentSource,
        target: &str,
        text: &str,
    ) -> Result<Self, ScriptError> {
        let place = source.place(target);
        let planned = super::planned::reader(source, target, text);
        let Some(target) = Target::find(source.subject, target) else {
            return Err(ScriptError::UnknownTarget {
                place,
                target: target.to_owned(),
            });
        };
        Ok(Self {
            target,
            planned,
            expression: engine.expression(text, place, source.subject)?,
        })
    }

    /// Changes a unit.
    pub(super) fn apply(&self, engine: &ScriptEngine, unit: &mut UnitScope) -> Result<(), ScriptError> {
        if engine.native_updates
            && let Some(read) = self.planned
        {
            if let super::planned::Read::Value(evaluate) = read {
                if let Some(value) = evaluate(unit) {
                    return self.assign(unit, value);
                }
            } else if let Target::Memory(name) = &self.target
                && read.copy_stage(unit, name).is_some()
            {
                return Ok(());
            }
        }
        let value = self.expression.evaluate(engine, unit)?;
        self.assign(unit, value)?;
        if engine.native_updates
            && let Some(read) = self.planned
        {
            read.assigned(unit);
        }
        Ok(())
    }

    pub(super) fn assign(&self, unit: &mut UnitScope, value: rhai::Dynamic) -> Result<(), ScriptError> {
        let actual = value.type_name();
        match &self.target {
            Target::Unit(field) => field.write(unit.unit_mut(), value),
            Target::Projectile(field) => field.write(unit.projectile_mut(), value),
            Target::Memory(name) => {
                unit.remember(name, value);
                Ok(())
            }
            Target::Own(name) => {
                unit.own_mut().insert(name.as_str().into(), value);
                Ok(())
            }
        }
        .map_err(|expected| self.expression.wrong_type(expected, actual))
    }
}
