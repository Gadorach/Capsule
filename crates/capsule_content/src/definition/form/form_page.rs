use serde::{Deserialize, Serialize};

use super::{FormField, FormPreview, FormTrial};

/// Fields that are shown together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormPage {
    /// The text of the editor that names the page.
    pub name: String,
    /// The fields.
    pub fields: Vec<FormField>,
    /// What tries a definition from this page, when it is not what tries it from the others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trial: Option<FormTrial>,
    /// What shows a definition beside this page, when it is not what is beside the others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<FormPreview>,
}
