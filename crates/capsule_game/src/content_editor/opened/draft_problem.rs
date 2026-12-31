use capsule_content::layer::DefinitionKey;
use capsule_content::library::LibraryError;

use super::DraftFault;
use crate::content_editor::choices::ValueNames;
use crate::report::causes;

/// What prevents the game from using the definitions of a mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftProblem {
    /// The definition that is not valid, if one is.
    pub key: Option<DefinitionKey>,
    /// What is wrong.
    pub fault: DraftFault,
    /// The error, for who knows the files of the mods.
    pub detail: String,
}

impl DraftProblem {
    /// What an error of the content says.
    pub fn of(error: &LibraryError) -> Self {
        let (key, fault) = match error {
            LibraryError::InvalidDefinition { key, field, .. } => {
                (Some(key), DraftFault::Field(field.parse().ok()))
            }
            LibraryError::MissingTarget { key, target } => (Some(key), DraftFault::Target(target.clone())),
            LibraryError::MissingDefinition { key } => (Some(key), DraftFault::Missing),
            _ => (None, DraftFault::Other),
        };
        Self {
            key: key.cloned(),
            fault,
            detail: causes(error),
        }
    }

    /// What is wrong, with the names that the player sees in the forms.
    pub fn told(&self, names: ValueNames) -> String {
        let text = match &self.fault {
            DraftFault::Field(_) => "refused_value",
            DraftFault::Target(_) => "missing_target",
            DraftFault::Missing => "missing_definition",
            DraftFault::Other => "refused_content",
        };
        let name = self
            .key
            .as_ref()
            .map(|key| names.definition(key))
            .unwrap_or_default();
        let text = names.texts.interface(text).replace("{name}", &name);
        match &self.fault {
            DraftFault::Field(place) => {
                let place = place.as_ref().map(|place| names.place(place)).unwrap_or_default();
                text.replace("{place}", &place)
            }
            DraftFault::Target(target) => text.replace("{target}", target.id.as_str()),
            DraftFault::Missing | DraftFault::Other => text,
        }
    }
}
