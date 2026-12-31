use serde::{Deserialize, Serialize};

use crate::definition::common::{DefinitionId, DisplayedText};

/// What a mod says about itself, in its `mod.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModificationManifest {
    /// Unique name, which other mods use to refer to this one.
    pub id: DefinitionId,
    /// Displayed name.
    pub name: DisplayedText,
    /// Version.
    pub version: String,
    /// Who made it.
    #[serde(default)]
    pub authors: Vec<String>,
    /// What it does, in a sentence.
    #[serde(default)]
    pub description: DisplayedText,
    /// Whether it is on until the player chooses.
    #[serde(default = "usually_on")]
    pub is_on: bool,
    /// Mods that must be present, and are loaded before.
    #[serde(default)]
    pub requires: Vec<DefinitionId>,
    /// Mods loaded before when they are present.
    #[serde(default)]
    pub load_after: Vec<DefinitionId>,
    /// Mods that cannot be present.
    #[serde(default)]
    pub conflicts: Vec<DefinitionId>,
}

impl ModificationManifest {
    /// A mod that needs no other one and has nothing to say.
    #[must_use]
    pub fn new(id: DefinitionId, version: &str) -> Self {
        Self {
            name: DisplayedText::Common(id.to_string()),
            id,
            version: version.to_owned(),
            authors: Vec::new(),
            description: DisplayedText::default(),
            is_on: usually_on(),
            requires: Vec::new(),
            load_after: Vec::new(),
            conflicts: Vec::new(),
        }
    }
}

const fn usually_on() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mod_has_one_name_or_one_for_each_language() {
        let named = |name: &str| {
            let manifest = format!("id = \"window\"\nversion = \"1.0.0\"\nname = {name}");
            let manifest: ModificationManifest = toml::from_str(&manifest).expect("a manifest");
            manifest.name
        };
        assert_eq!(named("\"HD\"").in_languages(["fr"]), "HD");
        let name = named("{ en = \"Full window\", fr = \"Plein cadre\" }");
        assert_eq!(name.in_languages(["fr", "en"]), "Plein cadre");
        assert_eq!(name.in_languages(["de"]), "Full window");
    }
}
