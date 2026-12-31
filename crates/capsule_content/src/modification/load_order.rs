use std::collections::BTreeMap;

use super::{Modification, ModificationError};
use crate::definition::common::DefinitionId;

/// Sorts mods so that each one comes after those it depends on, the parts of the game first and by name otherwise.
///
/// # Errors
/// Fails when a mod is missing, present twice, refused by another one, or part of a circle.
pub(super) fn sort_by_dependency(
    modifications: Vec<Modification>,
) -> Result<Vec<Modification>, ModificationError> {
    let mut waiting = by_name(modifications)?;
    check_presence(&waiting)?;

    let mut sorted = Vec::with_capacity(waiting.len());
    while !waiting.is_empty() {
        let ready = waiting
            .iter()
            .filter(|(_, modification)| !predecessors(modification).any(|id| waiting.contains_key(id)))
            .min_by_key(|(_, modification)| modification.role)
            .map(|(id, _)| id.clone());
        let Some(modification) = ready.and_then(|id| waiting.remove(&id)) else {
            return Err(ModificationError::Circle {
                ids: waiting.into_keys().collect(),
            });
        };
        sorted.push(modification);
    }
    Ok(sorted)
}

/// Finds each mod by its name.
///
/// # Errors
/// Fails when two mods have the same name.
pub(super) fn by_name(
    modifications: Vec<Modification>,
) -> Result<BTreeMap<DefinitionId, Modification>, ModificationError> {
    let mut named: BTreeMap<DefinitionId, Modification> = BTreeMap::new();
    for modification in modifications {
        let id = modification.manifest.id.clone();
        if let Some(first) = named.get(&id) {
            return Err(ModificationError::Duplicate {
                id,
                first: first.folder.clone(),
                second: modification.folder,
            });
        }
        named.insert(id, modification);
    }
    Ok(named)
}

/// The mods that one says it comes after.
pub(super) fn predecessors(modification: &Modification) -> impl Iterator<Item = &DefinitionId> {
    let manifest = &modification.manifest;
    manifest.requires.iter().chain(&manifest.load_after)
}

fn check_presence(present: &BTreeMap<DefinitionId, Modification>) -> Result<(), ModificationError> {
    for (id, modification) in present {
        let manifest = &modification.manifest;
        if let Some(missing) = manifest
            .requires
            .iter()
            .find(|needed| !present.contains_key(*needed))
        {
            return Err(ModificationError::MissingRequirement {
                id: id.clone(),
                missing: missing.clone(),
            });
        }
        if let Some(other) = manifest
            .conflicts
            .iter()
            .find(|other| present.contains_key(*other))
        {
            return Err(ModificationError::Conflict {
                id: id.clone(),
                other: other.clone(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modification::ModificationRole;

    fn modification(id: &str, fields: &str) -> Modification {
        let text = format!("id = '{id}'\nname = '{id}'\nversion = '1.0'\n{fields}");
        Modification {
            folder: id.into(),
            manifest: toml::from_str(&text).expect("valid manifest"),
            role: ModificationRole::Added,
        }
    }

    fn order(modifications: Vec<Modification>) -> Vec<String> {
        sort_by_dependency(modifications)
            .expect("valid mods")
            .into_iter()
            .map(|modification| modification.manifest.id.into())
            .collect()
    }

    #[test]
    fn mods_come_after_what_they_need() {
        let sorted = order(vec![
            modification("a_patch", "requires = ['weapons']"),
            modification("weapons", "load_after = ['core', 'absent']"),
            modification("core", ""),
        ]);
        assert_eq!(sorted, ["core", "weapons", "a_patch"]);
    }

    #[test]
    fn the_parts_of_the_game_come_first() {
        let part = |id: &str, fields: &str, role: ModificationRole| Modification {
            role,
            ..modification(id, fields)
        };
        let sorted = order(vec![
            modification("changes", ""),
            part("giants", "requires = ['modes']", ModificationRole::SharedMode),
            part("modes", "", ModificationRole::SharedMode),
            part("online", "", ModificationRole::Multiplayer),
        ]);
        assert_eq!(sorted, ["online", "modes", "giants", "changes"]);
    }

    #[test]
    fn a_missing_mod_is_an_error() {
        let result = sort_by_dependency(vec![modification("patch", "requires = ['weapons']")]);
        assert!(matches!(
            result,
            Err(ModificationError::MissingRequirement { .. })
        ));
    }

    #[test]
    fn a_circle_is_an_error() {
        let result = sort_by_dependency(vec![
            modification("first", "requires = ['second']"),
            modification("second", "requires = ['first']"),
        ]);
        assert!(matches!(result, Err(ModificationError::Circle { ids }) if ids.len() == 2));
    }

    #[test]
    fn refused_mods_are_an_error() {
        let result = sort_by_dependency(vec![
            modification("first", "conflicts = ['second']"),
            modification("second", ""),
        ]);
        assert!(matches!(result, Err(ModificationError::Conflict { .. })));
    }
}
