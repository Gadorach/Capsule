use std::fmt;

use capsule_content::layer::DefinitionKey;

/// Where the text of an expression is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptPlace {
    /// The definition.
    pub definition: DefinitionKey,
    /// Path of the field.
    pub field: String,
}

impl fmt::Display for ScriptPlace {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "`{}`, at `{}`", self.definition, self.field)
    }
}
