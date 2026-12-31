use capsule_authoring::knowledge::{FieldKnowledge, ValueShape};
use capsule_content::definition::form::{FormDefinition, FormField, FormSort};
use toml::{Table, Value};

/// What a place gets when the player puts something there.
#[derive(Debug, Clone, Copy)]
pub struct NewValue;

impl NewValue {
    /// What a field gets.
    pub fn of(field: Option<&FormField>, known: Option<&FieldKnowledge>) -> Value {
        let told = field.and_then(|field| {
            let first = field.choices.first().map(|choice| choice.value.clone());
            field.new.clone().or(first)
        });
        told.or_else(|| Self::known(known?))
            .unwrap_or_else(|| Value::String(String::new()))
    }

    /// What a table of a sort has.
    pub fn sorted(form: &FormDefinition, sort: &FormSort) -> Value {
        let mut table = Table::new();
        if let Some(sorts) = &form.sorts {
            table.insert(sorts.field.clone(), sort.value.clone().into());
        }
        table.extend(sort.new.clone());
        Value::Table(table)
    }

    /// Something like what the other definitions have.
    fn known(known: &FieldKnowledge) -> Option<Value> {
        let shape = known.shapes.first()?;
        Some(match shape {
            ValueShape::Truth => Value::Boolean(false),
            ValueShape::List => Value::Array(Vec::new()),
            _ => known.example.clone()?,
        })
    }
}
