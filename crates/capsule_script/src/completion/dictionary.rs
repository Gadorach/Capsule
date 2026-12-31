use std::any::type_name;
use std::collections::{BTreeMap, BTreeSet};

use rhai::{FLOAT, INT};
use toml::Value;

use crate::help::{FunctionHelp, FunctionOrigin, FunctionUse};

/// What a script can use besides what it writes itself.
#[derive(Debug, Clone, Default)]
pub struct Dictionary {
    /// The functions and the fields it is given.
    pub functions: Vec<FunctionHelp>,
    /// What some fields hold, by the type that has them, or `this`, then by their names.
    pub fields: BTreeMap<(String, String), Value>,
    /// What some functions give, by their name then by the first text they are given.
    pub results: BTreeMap<(String, String), Value>,
    /// The texts some parameters can be, by the name of the parameter.
    pub names: BTreeMap<String, Vec<String>>,
}

impl Dictionary {
    /// The functions and the fields of a name.
    pub fn named(&self, name: &str) -> impl Iterator<Item = &FunctionHelp> {
        self.functions.iter().filter(move |help| help.name == name)
    }

    /// The functions that are called without a value before their name.
    ///
    /// Those of a type of the game are written after its values, and so are those the language has for texts, arrays and maps.
    pub fn free(&self) -> impl Iterator<Item = &FunctionHelp> {
        let of_language = self
            .functions
            .iter()
            .filter(|help| help.origin == FunctionOrigin::Language);
        let common: BTreeSet<_> = of_language.map(FunctionHelp::owner).collect();
        let numbers = ["", type_name::<INT>(), type_name::<FLOAT>()];
        self.functions.iter().filter(move |help| {
            let owner = help.owner();
            let is_of_game = help.origin == FunctionOrigin::Game && common.contains(owner);
            help.written == FunctionUse::Call && (numbers.contains(&owner) || is_of_game)
        })
    }

    /// Whether some functions are written after a value of this type.
    #[must_use]
    pub fn has_type(&self, kind: &str) -> bool {
        self.functions
            .iter()
            .any(|help| help.is_of_value() && help.owner() == kind)
    }
}
