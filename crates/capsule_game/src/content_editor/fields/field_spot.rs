use capsule_authoring::knowledge::FieldKnowledge;
use capsule_content::definition::form::FormField;
use capsule_content::layer::DefinitionKey;
use capsule_content::place::{FieldPlace, FieldStep};
use toml::{Table, Value};

/// A place of a definition, with what is there and what can be.
#[derive(Debug, Clone)]
pub struct FieldSpot<'a> {
    /// The definition.
    pub key: DefinitionKey,
    /// The place.
    pub place: FieldPlace,
    /// Everything the definition has.
    pub table: &'a Table,
    /// How the place is shown, if a form tells it.
    pub field: Option<&'a FormField>,
    /// What the same place has in the other definitions.
    pub known: Option<&'a FieldKnowledge>,
    /// Number of lists between what the form tells and the place.
    pub depth: usize,
}

impl<'a> FieldSpot<'a> {
    /// What is there.
    pub fn value(&self) -> Option<&'a Value> {
        self.place.read(self.table)
    }

    /// The table that is there, which is the whole definition where there is no place.
    pub fn as_table(&self) -> Option<&'a Table> {
        if self.place.0.is_empty() {
            return Some(self.table);
        }
        self.value()?.as_table()
    }

    /// The items of the list that is there.
    pub fn items(&self) -> &'a [Value] {
        let items = self.value().and_then(Value::as_array);
        items.map(Vec::as_slice).unwrap_or_default()
    }

    /// A field of the table that is there.
    pub fn inside(&self, name: &str, field: Option<&'a FormField>) -> Self {
        Self {
            key: self.key.clone(),
            place: self.place.field(name),
            table: self.table,
            field,
            known: self.known.and_then(|known| known.field(self.as_table(), name)),
            depth: 0,
        }
    }

    /// Another field of the table that has this one.
    pub fn beside(&self, name: &str) -> Self {
        Self {
            place: self.place.beside(name),
            field: None,
            known: None,
            depth: 0,
            ..self.clone()
        }
    }

    /// What the table that is there has under a name, which is shown as the table says.
    pub fn entry(&self, name: &str) -> Self {
        Self {
            field: self.field,
            depth: self.depth + 1,
            ..self.inside(name, None)
        }
    }

    /// Whether the table that is there has names that are free, and the same sort of things under them.
    pub fn is_keyed(&self, table: &Table) -> bool {
        match self.field.filter(|field| self.depth == 0 && field.is_keyed) {
            Some(_) => true,
            None => {
                let is_free = self.known.is_some_and(|known| known.any_field.is_some());
                is_free && table.values().all(|value| value.is_table() || value.is_array())
            }
        }
    }

    /// A place that starts from this one.
    pub fn at(&self, place: &FieldPlace, field: Option<&'a FormField>) -> Self {
        let there = place.0.iter().fold(self.clone(), |spot, step| match step {
            FieldStep::Field(name) => spot.inside(name, field),
            FieldStep::Item(position) => spot.item(*position),
        });
        Self {
            field,
            depth: 0,
            ..there
        }
    }

    /// An item of the list that is there, which is shown as the list says.
    pub fn item(&self, position: usize) -> Self {
        Self {
            key: self.key.clone(),
            place: self.place.item(position),
            table: self.table,
            field: self.field,
            known: self.known.and_then(|known| known.items.as_deref()),
            depth: self.depth + 1,
        }
    }
}
