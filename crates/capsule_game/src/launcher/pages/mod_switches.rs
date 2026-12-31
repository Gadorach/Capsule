use std::collections::{BTreeMap, BTreeSet};

use capsule_content::definition::common::DefinitionId;
use capsule_content::modification::{Modification, ModificationManifest};

/// The mods of the player, and whether each of them is on.
///
/// The rules are those of the screen of the options.
#[derive(Debug, Clone, Default)]
pub struct ModSwitches {
    switches: Vec<ModSwitch>,
}

/// A mod, and whether it is on.
#[derive(Debug, Clone)]
pub struct ModSwitch {
    /// What it tells of itself.
    pub manifest: ModificationManifest,
    /// Whether it is on.
    pub is_on: bool,
    was_on: bool,
}

impl ModSwitches {
    /// The mods that the player turns on or off, as they are, in the order of their names in some languages.
    pub fn new(
        mut found: Vec<Modification>,
        choices: &BTreeMap<DefinitionId, bool>,
        languages: &[String],
    ) -> Self {
        let name = |manifest: &ModificationManifest| {
            let languages = languages.iter().map(String::as_str);
            manifest.name.in_languages(languages).to_owned()
        };
        found.retain(Modification::is_choice);
        found.sort_by_cached_key(|Modification { manifest, .. }| (name(manifest), manifest.id.clone()));
        let switches = found.into_iter().map(|Modification { manifest, .. }| {
            let is_on = choices.get(&manifest.id).copied().unwrap_or(manifest.is_on);
            ModSwitch {
                is_on,
                was_on: is_on,
                manifest,
            }
        });
        let mut switches = Self {
            switches: switches.collect(),
        };
        // A mod that lacks one it needs is not loaded, whatever the player has chosen.
        for place in 0..switches.switches.len() {
            if !switches.can_be_on(place) {
                switches.turn(place, false);
            }
        }
        for switch in &mut switches.switches {
            switch.was_on = switch.is_on;
        }
        switches
    }

    /// The mods.
    pub fn list(&self) -> &[ModSwitch] {
        &self.switches
    }

    /// Those that the player has turned on or off.
    pub fn changes(&self) -> BTreeMap<DefinitionId, bool> {
        let changed = self
            .switches
            .iter()
            .filter(|switch| switch.is_on != switch.was_on);
        changed
            .map(|switch| (switch.manifest.id.clone(), switch.is_on))
            .collect()
    }

    /// Turns a mod on with those it needs and without those it refuses, or off with those that need it.
    ///
    /// Nothing happens when something it needs is not there.
    pub fn turn(&mut self, place: usize, is_on: bool) {
        if is_on && !self.has_needs(place) || self.switches[place].is_on == is_on {
            return;
        }
        self.switches[place].is_on = is_on;
        let own = self.switches[place].manifest.clone();
        if is_on {
            for needed in &own.requires {
                if let Some(needed) = self.place(needed) {
                    self.turn(needed, true);
                }
            }
        }
        for other in (0..self.switches.len()).filter(|other| *other != place) {
            let manifest = &self.switches[other].manifest;
            let must_be_off = if is_on {
                own.conflicts.contains(&manifest.id) || manifest.conflicts.contains(&own.id)
            } else {
                manifest.requires.contains(&own.id)
            };
            if must_be_off {
                self.turn(other, false);
            }
        }
    }

    /// Whether everything a mod needs is there.
    pub fn has_needs(&self, place: usize) -> bool {
        self.needs(place).is_some()
    }

    /// Whether everything a mod needs is on.
    fn can_be_on(&self, place: usize) -> bool {
        let needs = self.needs(place);
        needs.is_some_and(|needs| needs.iter().all(|needed| self.switches[*needed].is_on))
    }

    /// Positions of the mods that one needs and of those that they need, or nothing when one of them is not there.
    fn needs(&self, place: usize) -> Option<BTreeSet<usize>> {
        let mut needs = BTreeSet::new();
        let mut asking = vec![place];
        while let Some(place) = asking.pop() {
            for needed in &self.switches[place].manifest.requires {
                let needed = self.place(needed)?;
                // Two mods can need each other.
                if needs.insert(needed) {
                    asking.push(needed);
                }
            }
        }
        Some(needs)
    }

    fn place(&self, id: &DefinitionId) -> Option<usize> {
        self.switches.iter().position(|switch| switch.manifest.id == *id)
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::modification::ModificationRole;

    use super::*;

    fn switches(mods: &[(&str, &str)], choices: &[(&str, bool)]) -> ModSwitches {
        let found = mods.iter().map(|(id, fields)| Modification {
            folder: (*id).into(),
            manifest: toml::from_str(&format!("id = '{id}'\nname = '{id}'\nversion = '1.0'\n{fields}"))
                .expect("a valid manifest"),
            role: ModificationRole::Added,
        });
        let choices = choices.iter().map(|(id, is_on)| (named(id), *is_on));
        ModSwitches::new(found.collect(), &choices.collect(), &[])
    }

    fn named(id: &str) -> DefinitionId {
        id.parse().expect("a valid name")
    }

    fn on(switches: &ModSwitches) -> Vec<&str> {
        let on = switches.list().iter().filter(|switch| switch.is_on);
        on.map(|switch| switch.manifest.id.as_str()).collect()
    }

    const MODS: [(&str, &str); 4] = [
        ("wide", "is_on = false\nconflicts = ['core']"),
        ("core", ""),
        ("patch", "requires = ['weapons']"),
        ("weapons", "requires = ['core']"),
    ];

    #[test]
    fn a_mod_goes_with_those_it_needs_and_without_those_it_refuses() {
        let mut switches = switches(&MODS, &[]);
        assert_eq!(on(&switches), ["core", "patch", "weapons"]);
        assert_eq!(switches.changes(), BTreeMap::new());
        switches.turn(3, true);
        assert_eq!(on(&switches), ["wide"]);
        switches.turn(1, true);
        assert_eq!(on(&switches), ["core", "patch", "weapons"]);
        // What the player has gone back on is not a change.
        assert_eq!(switches.changes(), BTreeMap::new());
        switches.turn(2, false);
        assert_eq!(
            switches.changes(),
            [(named("patch"), false), (named("weapons"), false)].into()
        );
    }

    #[test]
    fn a_mod_that_lacks_another_one_stays_off() {
        let mut switches = switches(&[("patch", "requires = ['gone']"), ("wide", "")], &[]);
        assert_eq!(on(&switches), ["wide"]);
        assert!(!switches.has_needs(0));
        switches.turn(0, true);
        assert_eq!(on(&switches), ["wide"]);
        assert_eq!(switches.changes(), BTreeMap::new());
    }

    #[test]
    fn two_mods_that_need_each_other_go_together() {
        let mods = [("left", "requires = ['right']"), ("right", "requires = ['left']")];
        let mut switches = switches(&mods, &[]);
        assert_eq!(on(&switches), ["left", "right"]);
        switches.turn(0, false);
        assert_eq!(on(&switches), Vec::<&str>::new());
        switches.turn(1, true);
        assert_eq!(on(&switches), ["left", "right"]);
    }

    #[test]
    fn the_player_has_the_last_word() {
        let switches = switches(&MODS, &[("weapons", false), ("wide", false), ("gone", true)]);
        assert_eq!(on(&switches), ["core"]);
    }
}
