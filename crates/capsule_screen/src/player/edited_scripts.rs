use std::collections::BTreeMap;

use capsule_content::definition::common::DefinitionId;

use super::EditedScreen;

/// Scripts that replace those of the content without loading it again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EditedScripts {
    /// Those of the screens.
    pub screens: BTreeMap<DefinitionId, EditedScreen>,
    /// Those the screens share.
    pub shared: BTreeMap<DefinitionId, String>,
}
