use std::cell::RefCell;
use std::rc::Rc;

use capsule_authoring::bench::Workbench;
use capsule_content::asset::AssetReference;
use capsule_content::definition::DefinitionKind;
use capsule_content::definition::form::{
    ChoiceSource, DefinitionSource, ItemSource, KeySource, MessageSource, PositionSource, SeenPiece,
};
use capsule_content::library::ContentLibrary;
use capsule_model::scene::SceneFile;
use capsule_model::text::{MarkedText, TextFile};
use toml::{Table, Value};
use tracing::warn;

use super::{Choice, SeenColours, ValueNames, in_order};

/// The choices that the sources of the forms give, which are only made again when a definition has changed.
#[derive(Debug, Default)]
pub struct ChoiceShelf {
    /// The number of changes the definitions had when the choices were made.
    revision: u64,
    made: RefCell<Vec<(ChoiceSource, Rc<[Choice]>)>>,
    /// The models that show the colours of choices, or nothing for those that cannot be read.
    models: RefCell<Vec<(AssetReference, Option<Rc<SceneFile>>)>>,
}

impl ChoiceShelf {
    /// Forgets the choices that depend on definitions that have changed.
    pub fn follow(&mut self, bench: &Workbench) {
        if self.revision != bench.revision() {
            self.revision = bench.revision();
            // The files of the disc do not change.
            self.made
                .get_mut()
                .retain(|(source, _)| matches!(source, ChoiceSource::Messages(_)));
        }
    }

    /// Forgets the models, which another editor has changed.
    pub fn forget_models(&mut self) {
        self.models.get_mut().clear();
    }

    /// The colours that a piece of a model has, as the mods make it.
    pub fn colours(&self, seen: &SeenPiece, library: &ContentLibrary) -> Option<SeenColours> {
        let known = self
            .models
            .borrow()
            .iter()
            .find(|(known, _)| *known == seen.model)
            .map(|(_, model)| model.clone());
        let model = known.unwrap_or_else(|| {
            let model = match library.model::<SceneFile>(&seen.model) {
                Ok(model) => Some(Rc::new(model)),
                Err(error) => {
                    warn!("the model that shows the colours cannot be read: {error}");
                    None
                }
            };
            self.models.borrow_mut().push((seen.model.clone(), model.clone()));
            model
        });
        SeenColours::of(&*model?, seen)
    }

    /// Every definition of a kind.
    pub fn definitions(&self, kind: DefinitionKind, names: ValueNames) -> Rc<[Choice]> {
        let source = DefinitionSource {
            definitions: kind,
            value: None,
            shows: None,
            without: None,
        };
        self.kept(&ChoiceSource::Definitions(source.clone()), || {
            definitions(&source, names)
        })
    }

    /// What a source gives to a definition that has a table.
    pub fn choices(&self, source: &ChoiceSource, names: ValueNames, table: &Table) -> Rc<[Choice]> {
        match source {
            ChoiceSource::Definitions(told) => self.kept(source, || definitions(told, names)),
            ChoiceSource::Messages(told) => self.kept(source, || messages(told, names.library)),
            ChoiceSource::Positions(told) => self.kept(source, || positions(told, names)),
            ChoiceSource::Items(told) => self.kept(source, || items(told, names)),
            // Each definition has its own names.
            ChoiceSource::Keys(told) => keys(told, names, table).into(),
        }
    }

    /// What a source has given already, or what it gives now.
    fn kept(&self, source: &ChoiceSource, make: impl FnOnce() -> Vec<Choice>) -> Rc<[Choice]> {
        let known = self
            .made
            .borrow()
            .iter()
            .find(|(known, _)| known == source)
            .cloned();
        if let Some((_, choices)) = known {
            return choices;
        }
        let choices: Rc<[Choice]> = make().into();
        self.made.borrow_mut().push((source.clone(), Rc::clone(&choices)));
        choices
    }
}

fn definitions(source: &DefinitionSource, names: ValueNames) -> Vec<Choice> {
    let keys = names.bench.keys().filter(|key| key.kind == source.definitions);
    keys.filter_map(|key| {
        let table = names.bench.table(key)?;
        if source
            .without
            .as_ref()
            .is_some_and(|place| place.read(table).is_some())
        {
            return None;
        }
        let shown = source.shows.as_ref().and_then(|place| place.read(table));
        Some(Choice {
            value: match &source.value {
                Some(place) => place.read(table)?.clone(),
                None => Value::String(key.id.to_string()),
            },
            label: shown
                .and_then(|text| names.text(text))
                .unwrap_or_else(|| names.definition(key)),
            said: None,
            colour: None,
            names: Some(key.clone()),
        })
    })
    .collect()
}

fn messages(source: &MessageSource, library: &ContentLibrary) -> Vec<Choice> {
    let file = match library.assets.decode::<TextFile>(&source.messages) {
        Ok(file) => file,
        Err(error) => {
            warn!("the texts cannot be read: {error}");
            return Vec::new();
        }
    };
    let texts = file.groups.get(source.group).into_iter().flatten();
    texts
        .zip(0..)
        .map(|(tokens, number)| {
            let said = MarkedText::read(&file.read(tokens));
            Choice {
                value: Value::Integer(number),
                label: said.plain().to_owned(),
                said: Some(said),
                colour: None,
                names: None,
            }
        })
        .collect()
}

fn keys(source: &KeySource, names: ValueNames, table: &Table) -> Vec<Choice> {
    let there = source.keys.read(table).and_then(Value::as_table);
    let there = there.into_iter().flat_map(in_order);
    there
        .map(|name| Choice {
            value: Value::String(name.to_owned()),
            label: names.choice(name),
            said: None,
            colour: None,
            names: None,
        })
        .collect()
}

fn items(source: &ItemSource, names: ValueNames) -> Vec<Choice> {
    let address = &source.values;
    let table = names.bench.table(&address.key());
    let list = table.and_then(|table| address.at.read(table));
    let items = list.and_then(Value::as_array).into_iter().flatten();
    items
        .map(|item| Choice {
            value: item.clone(),
            label: item
                .as_str()
                .map_or_else(|| item.to_string(), |text| names.choice(text)),
            said: None,
            colour: None,
            names: None,
        })
        .collect()
}

fn positions(source: &PositionSource, names: ValueNames) -> Vec<Choice> {
    let address = &source.positions;
    let table = names.bench.table(&address.key());
    let list = table.and_then(|table| address.at.read(table));
    let items = list.and_then(Value::as_array).into_iter().flatten();
    let named = source.items.as_ref().map(|source| definitions(source, names));
    items
        .take(source.count.unwrap_or(usize::MAX))
        .zip(0_i64..)
        .map(|(item, number)| {
            let shown = source.shows.as_ref().zip(item.as_table());
            let shown = shown.and_then(|(place, item)| names.text(place.read(item)?));
            let mut named = named.iter().flatten();
            let named = named.find(|choice| choice.value == *item);
            Choice {
                value: Value::Integer(number),
                label: shown
                    .or_else(|| Some(named?.label.clone()))
                    .or_else(|| {
                        names
                            .texts
                            .choice(&format!("{}_{number}", source.named.as_ref()?))
                            .map(str::to_owned)
                    })
                    .or_else(|| Some(names.choice(item.as_str()?)))
                    .unwrap_or_else(|| number.to_string()),
                said: None,
                colour: None,
                names: None,
            }
        })
        .collect()
}
