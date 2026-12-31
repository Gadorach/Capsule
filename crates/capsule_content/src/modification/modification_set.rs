use std::collections::{BTreeMap, BTreeSet};

use super::load_order::{by_name, predecessors, sort_by_dependency};
use super::{Modification, ModificationError};
use crate::definition::common::DefinitionId;

/// The mods of the player.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModificationSet {
    /// Those that are on, in the order they are loaded.
    pub loaded: Vec<Modification>,
    /// Those that are off, by name.
    pub idle: Vec<Modification>,
}

impl ModificationSet {
    /// Whether a mod is on.
    #[must_use]
    pub fn is_on(&self, id: &DefinitionId) -> bool {
        self.loaded.iter().any(|loaded| loaded.manifest.id == *id)
    }

    /// Whether a mod says it comes after another one, or after one that does.
    #[must_use]
    pub fn comes_after(&self, id: &DefinitionId, other: &DefinitionId) -> bool {
        let mut waiting = vec![id];
        let mut seen = BTreeSet::new();
        while let Some(current) = waiting.pop() {
            let mut mods = self.loaded.iter().chain(&self.idle);
            let known = mods.find(|known| known.manifest.id == *current);
            for before in known.into_iter().flat_map(predecessors) {
                if before == other {
                    return true;
                }
                if seen.insert(before) {
                    waiting.push(before);
                }
            }
        }
        false
    }

    /// Separates the mods that are on from the others.
    ///
    /// A mod that needs one that is off is off too, whatever the player has chosen.
    ///
    /// # Errors
    /// Fails when two mods have the same name, or when those that are on cannot be loaded together.
    pub fn choose(
        found: Vec<Modification>,
        choices: &BTreeMap<DefinitionId, bool>,
    ) -> Result<Self, ModificationError> {
        let mut loaded = by_name(found)?;
        let is_off = |id: &DefinitionId, modification: &mut Modification| {
            let choice = choices.get(id).copied();
            modification.is_choice() && !choice.unwrap_or(modification.manifest.is_on)
        };
        let mut idle: BTreeMap<_, _> = loaded.extract_if(.., is_off).collect();
        loop {
            let needs_idle = |_: &DefinitionId, modification: &mut Modification| {
                let mut needed = modification.manifest.requires.iter();
                needed.any(|id| idle.contains_key(id))
            };
            let dependent: Vec<_> = loaded.extract_if(.., needs_idle).collect();
            if dependent.is_empty() {
                break;
            }
            idle.extend(dependent);
        }
        Ok(Self {
            loaded: sort_by_dependency(loaded.into_values().collect())?,
            idle: idle.into_values().collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modification::ModificationRole;

    fn modification(id: &str, fields: &str) -> Modification {
        let text = format!("id = '{id}'\nname = '{id}'\nversion = '1.0'\n{fields}");
        Modification {
            folder: id.into(),
            manifest: toml::from_str(&text).expect("a valid manifest"),
            role: ModificationRole::Added,
        }
    }

    fn choose(choices: &[(&str, bool)]) -> Result<[Vec<String>; 2], ModificationError> {
        let found = vec![
            modification("core", ""),
            modification("patch", "requires = ['weapons']"),
            modification("weapons", "requires = ['core']"),
            modification("wide", "is_on = false\nconflicts = ['core']"),
        ];
        let choices = choices
            .iter()
            .map(|(id, is_on)| (id.parse().expect("a valid name"), *is_on))
            .collect();
        let set = ModificationSet::choose(found, &choices)?;
        let names = |modifications: Vec<Modification>| {
            let names = modifications.into_iter().map(|one| one.manifest.id.into());
            names.collect()
        };
        Ok([names(set.loaded), names(set.idle)])
    }

    #[test]
    fn a_mod_says_whether_it_is_on_until_the_player_chooses() {
        let expected = [vec!["core", "weapons", "patch"], vec!["wide"]];
        assert_eq!(choose(&[]).expect("valid mods"), expected);
        let expected = [vec!["wide"], vec!["core", "patch", "weapons"]];
        let choices = [("core", false), ("wide", true)];
        assert_eq!(choose(&choices).expect("valid mods"), expected);
    }

    #[test]
    fn a_mod_is_off_with_what_it_needs() {
        let choices = [("weapons", false), ("patch", true), ("gone", true)];
        let expected = [vec!["core"], vec!["patch", "weapons", "wide"]];
        assert_eq!(choose(&choices).expect("valid mods"), expected);
    }

    #[test]
    fn nobody_turns_off_what_lets_several_computers_play_together() {
        let part = |id: &str, role| Modification {
            role,
            ..modification(id, "is_on = false")
        };
        let found = vec![
            part("online", ModificationRole::Multiplayer),
            part("coop", ModificationRole::SharedMode),
        ];
        let choices = [("online", false), ("coop", true)];
        let choices = choices.map(|(id, is_on)| (id.parse().expect("a valid name"), is_on));
        let on = |choices: BTreeMap<_, _>| {
            let set = ModificationSet::choose(found.clone(), &choices).expect("valid mods");
            let ids = set.loaded.into_iter().map(|one| one.manifest.id.to_string());
            ids.collect::<Vec<_>>()
        };
        assert_eq!(on(BTreeMap::new()), ["online"]);
        assert_eq!(on(choices.into()), ["online", "coop"]);
    }

    #[test]
    fn a_set_tells_which_mods_are_on() {
        let set = ModificationSet {
            loaded: vec![modification("core", "")],
            idle: vec![modification("wide", "")],
        };
        let is_on = |id: &str| set.is_on(&id.parse().expect("a valid name"));
        assert_eq!(["core", "wide", "gone"].map(is_on), [true, false, false]);
    }

    #[test]
    fn a_set_tells_which_mods_come_after_others() {
        let set = ModificationSet {
            loaded: vec![
                modification("core", ""),
                modification("weapons", "load_after = ['core']"),
            ],
            idle: vec![modification("patch", "requires = ['weapons']")],
        };
        let id = |id: &str| id.parse::<DefinitionId>().expect("a valid name");
        let comes_after = |one: &str, other: &str| set.comes_after(&id(one), &id(other));
        assert!(comes_after("weapons", "core") && comes_after("patch", "core"));
        assert!(
            !comes_after("core", "patch") && !comes_after("core", "core") && !comes_after("gone", "core")
        );
    }

    #[test]
    fn mods_that_are_on_still_refuse_each_other() {
        let result = choose(&[("wide", true)]);
        assert!(matches!(result, Err(ModificationError::Conflict { .. })));
    }

    #[test]
    fn a_name_is_for_one_mod_even_when_it_is_off() {
        let found = vec![modification("core", "is_on = false"); 2];
        let result = ModificationSet::choose(found, &BTreeMap::new());
        assert!(matches!(result, Err(ModificationError::Duplicate { .. })));
    }
}
