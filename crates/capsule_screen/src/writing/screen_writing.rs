use std::collections::BTreeMap;

use capsule_content::definition::{DefinitionKind, ScreenDefinition};
use capsule_content::library::ContentLibrary;
use capsule_script::completion::Dictionary;
use capsule_script::fault::ScriptFault;
use capsule_script::help::engine_help;
use toml::{Table, Value};

use crate::input::ScreenButton;
use crate::script::{PrintedLines, SCREEN, ScreenEngine, filling_names};

/// The field of a screen that has the values of its definition.
const VALUES: &str = "values";
/// The function of a screen that gives the definitions of a family.
const DEFINITIONS: &str = "definitions";

/// Helps to write the scripts of the screens and those they share.
#[derive(Debug)]
pub struct ScreenWriting {
    engine: ScreenEngine,
    /// What every screen can use.
    common: Dictionary,
}

impl ScreenWriting {
    /// Reads what the content of the game gives to every screen.
    #[must_use]
    pub fn new(library: &ContentLibrary) -> Self {
        let engine = ScreenEngine::new(&PrintedLines::default());
        let common = Dictionary {
            functions: engine_help(engine.compiler()),
            results: definitions(library),
            names: names(library),
            ..Dictionary::default()
        };
        Self { engine, common }
    }

    /// What the scripts of some screens can use, the values of the first ones coming first.
    #[must_use]
    pub fn dictionary<'a>(&self, screens: impl IntoIterator<Item = &'a ScreenDefinition>) -> Dictionary {
        let mut dictionary = self.common.clone();
        let mut values = Table::new();
        let mut names = BTreeMap::<&str, Vec<String>>::new();
        for screen in screens {
            for (name, value) in &screen.values {
                values.entry(name).or_insert_with(|| value.clone());
            }
            names
                .entry("scene")
                .or_default()
                .extend(screen.scenes.keys().cloned());
            names
                .entry("file")
                .or_default()
                .extend(screen.texts.keys().cloned());
        }
        for (parameter, mut known) in names {
            known.sort();
            known.dedup();
            dictionary.names.insert(parameter.to_owned(), known);
        }
        let field = (SCREEN.to_owned(), VALUES.to_owned());
        dictionary.fields.insert(field, Value::Table(values));
        dictionary
    }

    /// Why a text is not a script, if it is not one.
    #[must_use]
    pub fn fault(&self, script: &str) -> Option<ScriptFault> {
        let compiled = self.engine.compiler().compile(script);
        compiled.err().map(|error| ScriptFault::of_text(&error))
    }
}

/// What each family of definitions has, the tables being the only ones whose content is told.
fn definitions(library: &ContentLibrary) -> BTreeMap<(String, String), Value> {
    let mut families = BTreeMap::<DefinitionKind, Table>::new();
    for (key, definition) in library.tables.definitions() {
        let is_told = key.kind == DefinitionKind::Table;
        let content = if is_told {
            definition.table.clone()
        } else {
            Table::new()
        };
        let family = families.entry(key.kind).or_default();
        family.insert(key.id.to_string(), Value::Table(content));
    }
    let families = families.into_iter().map(|(kind, family)| {
        let name = (DEFINITIONS.to_owned(), kind.folder().to_owned());
        (name, Value::Table(family))
    });
    families.collect()
}

/// The texts that the parameters of the functions can be, by the names of the parameters.
fn names(library: &ContentLibrary) -> BTreeMap<String, Vec<String>> {
    let of = |kind: DefinitionKind| {
        let keys = library.tables.definitions().keys();
        keys.filter(move |key| key.kind == kind)
            .map(|key| key.id.to_string())
            .collect::<Vec<_>>()
    };
    let known = [
        ("borg", of(DefinitionKind::Borg)),
        (
            "button",
            ScreenButton::NAMES.map(|(name, _)| name.to_owned()).into(),
        ),
        ("film", of(DefinitionKind::Film)),
        ("filling", filling_names().map(str::to_owned).into()),
        (
            "kind",
            DefinitionKind::ALL.map(|kind| kind.folder().to_owned()).into(),
        ),
        ("next", of(DefinitionKind::Screen)),
        ("rules", of(DefinitionKind::Rules)),
        ("style", of(DefinitionKind::Lettering)),
    ];
    known
        .into_iter()
        .map(|(parameter, texts)| (parameter.to_owned(), texts))
        .collect()
}
