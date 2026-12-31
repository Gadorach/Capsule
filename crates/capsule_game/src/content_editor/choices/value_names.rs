use std::collections::BTreeMap;
use std::rc::Rc;

use capsule_authoring::bench::Workbench;
use capsule_authoring::knowledge::FieldKnowledge;
use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::{DefinitionId, LocalisedText};
use capsule_content::definition::form::{ChoiceSource, FormDefinition, FormField};
use capsule_content::layer::DefinitionKey;
use capsule_content::library::ContentLibrary;
use capsule_content::place::{FieldPlace, FieldStep};
use toml::{Table, Value};

use super::{Choice, ChoiceShelf, is_localised, on_one_line, split_number};
use crate::interface::InterfaceTexts;

/// Field that has the name of most definitions.
const NAME: &str = "name";
/// What separates the parts of a name.
const SEPARATOR: &str = " - ";
/// Between a field and what is inside it.
const STEP: &str = " > ";
/// Most texts of a field that are a choice, when no form tells it.
const MOST_TEXTS: usize = 40;

/// What the player reads for the fields, their values and the definitions.
#[derive(Debug, Clone, Copy)]
pub struct ValueNames<'a> {
    /// The definitions.
    pub bench: &'a Workbench,
    /// How they are shown.
    pub forms: &'a BTreeMap<DefinitionId, FormDefinition>,
    /// The texts of the editor.
    pub texts: &'a InterfaceTexts,
    /// The choices of the forms.
    pub shelf: &'a ChoiceShelf,
    /// Everything the game knows.
    pub library: &'a ContentLibrary,
}

impl ValueNames<'_> {
    /// What a field is.
    pub fn field(&self, name: &str) -> String {
        let known = self.texts.field(name).map(str::to_owned);
        known
            .or_else(|| self.numbered(name))
            .unwrap_or_else(|| plain(name))
    }

    /// What a place in a definition is, from the outside to the inside.
    pub fn place(&self, place: &FieldPlace) -> String {
        let steps = place.0.iter().map(|step| match step {
            FieldStep::Field(name) => self.field(name),
            FieldStep::Item(position) => (position + 1).to_string(),
        });
        steps.collect::<Vec<_>>().join(STEP)
    }

    /// What a value that has a text is.
    pub fn choice(&self, text: &str) -> String {
        let known = self.texts.choice(text).map(str::to_owned);
        known
            .or_else(|| self.numbered(text))
            .unwrap_or_else(|| text.to_owned())
    }

    /// The name of something that is only one of several, as the third music is.
    fn numbered(&self, name: &str) -> Option<String> {
        let (kind, number) = split_number(name)?;
        Some(format!("{} {number}", self.texts.field(kind)?))
    }

    /// What a kind of definitions is.
    pub fn kind(&self, kind: DefinitionKind) -> String {
        self.field(kind.folder())
    }

    /// The text in the languages of the player, when a value is one.
    pub fn text(&self, value: &Value) -> Option<String> {
        let languages = value.as_table().filter(|_| is_localised(value))?.iter();
        let texts = languages.map(|(language, text)| Some((language.clone(), text.as_str()?.to_owned())));
        let text = LocalisedText(texts.collect::<Option<_>>()?);
        let text = self.texts.choose(&text)?;
        (!text.is_empty()).then(|| on_one_line(text))
    }

    /// The name of a definition, or its identifier when it has none.
    pub fn definition(&self, key: &DefinitionKey) -> String {
        let name = self
            .bench
            .table(key)
            .and_then(|table| self.name_of(key.kind, table));
        name.or_else(|| self.called(key))
            .unwrap_or_else(|| self.choice(key.id.as_str()))
    }

    /// The name that a list gives to a definition.
    fn called(&self, key: &DefinitionKey) -> Option<String> {
        let source = self.form_of(key.kind)?.called.as_ref()?;
        let mut keys = self.bench.keys().filter(|other| other.kind == key.kind);
        let position = keys.position(|other| other == key)?;
        let source = ChoiceSource::Positions(source.clone());
        let named = self.shelf.choices(&source, *self, self.bench.table(key)?);
        Some(named.get(position)?.label.clone())
    }

    /// How the definitions of a kind are shown.
    pub fn form_of(&self, kind: DefinitionKind) -> Option<&FormDefinition> {
        self.forms.values().find(|form| form.kind == Some(kind))
    }

    /// Whether a field of the definitions of a kind is a part that is shown or heard by itself.
    pub fn is_part(&self, kind: DefinitionKind, field: &str) -> bool {
        let preview = self.form_of(kind).and_then(|form| form.preview.as_ref());
        preview.is_some_and(|preview| preview.parts.iter().any(|part| part == field))
    }

    /// The name that a definition gives itself.
    fn name_of(&self, kind: DefinitionKind, table: &Table) -> Option<String> {
        if let Some(name) = table.get(NAME).and_then(|name| self.text(name)) {
            return Some(name);
        }
        let form = self.form_of(kind)?;
        let parts = form
            .shows
            .iter()
            .filter_map(|place| self.part(form, table, place));
        let parts = parts.collect::<Vec<_>>();
        (!parts.is_empty()).then(|| parts.join(SEPARATOR))
    }

    /// What a place adds to the name of the definition that has it.
    fn part(&self, form: &FormDefinition, table: &Table, place: &FieldPlace) -> Option<String> {
        let value = place.read(table)?;
        if let Some(text) = self.text(value) {
            return Some(text);
        }
        let mut fields = form.every_field();
        if let Some(field) = fields.find(|field| place.0.starts_with(&field.at.0)) {
            if field
                .choices
                .iter()
                .any(|choice| choice.is_blank && choice.value == *value)
            {
                return None;
            }
            let choices = self.told_choices(field, table);
            if let Some(choice) = choices.into_iter().find(|choice| choice.value == *value) {
                return Some(choice.label);
            }
        }
        // The last name of the place tells what the value names: a commander, a borg.
        let id = value.as_str()?.parse::<DefinitionId>().ok()?;
        let named = [
            DefinitionKind::Commander,
            DefinitionKind::Borg,
            DefinitionKind::Stage,
        ];
        let mut keys = named
            .into_iter()
            .map(|kind| DefinitionKey { kind, id: id.clone() });
        let key = keys.find(|key| self.bench.table(key).is_some())?;
        Some(self.definition(&key))
    }

    /// What a field can have, if it is a choice.
    ///
    /// `table` is everything that the definition has.
    pub fn choices(
        &self,
        field: Option<&FormField>,
        known: Option<&FieldKnowledge>,
        table: &Table,
    ) -> Option<Rc<[Choice]>> {
        if let Some(field) = field {
            if let ([], [from]) = (&field.choices[..], &field.from[..]) {
                return Some(self.shelf.choices(from, *self, table));
            }
            if !(field.choices.is_empty() && field.from.is_empty()) {
                return Some(self.told_choices(field, table).into());
            }
        }
        let known = known?;
        if let Some(kind) = known.names {
            return Some(self.shelf.definitions(kind, *self));
        }
        let is_choice = (2..=MOST_TEXTS).contains(&known.texts.len());
        is_choice.then(|| {
            let texts = known.texts.iter().map(|text| Choice {
                value: Value::String(text.clone()),
                label: self.choice(text),
                said: None,
                colour: None,
                names: None,
            });
            texts.collect()
        })
    }

    /// The choices that a form gives to a field, the first one of each value telling what it is.
    fn told_choices(&self, field: &FormField, table: &Table) -> Vec<Choice> {
        let mut choices: Vec<_> = field
            .choices
            .iter()
            .map(|choice| {
                let text = choice.name.as_deref().or(choice.value.as_str());
                Choice {
                    label: text.map_or_else(|| choice.value.to_string(), |text| self.choice(text)),
                    value: choice.value.clone(),
                    said: None,
                    colour: choice.colour,
                    names: None,
                }
            })
            .collect();
        for source in &field.from {
            for choice in self.shelf.choices(source, *self, table).iter() {
                if choices.iter().all(|known| known.value != choice.value) {
                    choices.push(choice.clone());
                }
            }
        }
        choices
    }
}

/// The name of a field that no text of the editor tells, in a readable way.
fn plain(name: &str) -> String {
    let mut letters = name.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect::<String>().replace('_', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_field_is_still_readable() {
        assert_eq!(plain("most_units"), "Most units");
        assert_eq!(plain(""), "");
    }
}
