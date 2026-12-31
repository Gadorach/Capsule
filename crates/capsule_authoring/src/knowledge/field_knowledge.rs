use std::collections::{BTreeMap, BTreeSet};

use capsule_content::definition::DefinitionKind;
use toml::{Table, Value};

use super::ValueShape;

/// Fields that tell what the table they are in is, the others depending on them.
const DISCRIMINANTS: [&str; 4] = ["act", "test", "shape", "way"];
/// Most texts that are remembered for a field: more of them are not a choice.
const MOST_TEXTS: usize = 400;
/// Fewest names from which those of the fields of a table can be free.
const FEWEST_FREE_NAMES: usize = 8;
/// Share of the tables that has a field on average, under which the names of the fields are free.
const FREE_SHARE: f64 = 0.3;

/// What the values at a place of the definitions of a kind are like.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FieldKnowledge {
    /// How many values have been seen.
    pub uses: usize,
    /// What sorts of things they are.
    pub shapes: BTreeSet<ValueShape>,
    /// The least and the greatest of the numbers.
    pub range: Option<[f64; 2]>,
    /// The texts, unless there are too many of them to be a choice.
    pub texts: BTreeSet<String>,
    /// The kind of definitions that the texts name, if they do.
    pub names: Option<DefinitionKind>,
    /// What is known of each field of the tables.
    pub fields: BTreeMap<String, Self>,
    /// What is known of any field of the tables, when their names are free.
    pub any_field: Option<Box<Self>>,
    /// What is known of the items of the lists.
    pub items: Option<Box<Self>>,
    /// The field that tells what a table is, and what is known of the tables of each sort.
    pub variants: Option<(String, BTreeMap<String, Self>)>,
    /// One of the values, to make another one like it.
    pub example: Option<Value>,
    has_too_many_texts: bool,
}

impl FieldKnowledge {
    /// Learns from one more value.
    pub fn learn(&mut self, value: &Value) {
        self.uses += 1;
        self.shapes.insert(ValueShape::of(value));
        if self.example.is_none() {
            self.example = Some(value.clone());
        }
        match value {
            Value::Integer(number) => self.count(*number as f64),
            Value::Float(number) => self.count(*number),
            Value::String(text) => self.remember(text),
            Value::Array(items) => {
                let known = self.items.get_or_insert_default();
                items.iter().for_each(|item| known.learn(item));
            }
            Value::Table(table) => self.learn_fields(table),
            Value::Boolean(_) | Value::Datetime(_) => {}
        }
    }

    /// Learns from one more definition.
    pub fn learn_table(&mut self, table: &Table) {
        self.uses += 1;
        self.shapes.insert(ValueShape::Table);
        self.learn_fields(table);
    }

    fn learn_fields(&mut self, table: &Table) {
        for (name, value) in table {
            self.fields.entry(name.clone()).or_default().learn(value);
        }
        let sort = DISCRIMINANTS
            .iter()
            .find_map(|field| Some((*field, table.get(*field)?.as_str()?)));
        let Some((field, sort)) = sort else {
            return;
        };
        let (_, sorts) = self
            .variants
            .get_or_insert_with(|| (field.to_owned(), BTreeMap::new()));
        let known = sorts.entry(sort.to_owned()).or_default();
        known.uses += 1;
        if known.example.is_none() {
            known.example = Some(Value::Table(table.clone()));
        }
        for (name, value) in table {
            known.fields.entry(name.clone()).or_default().learn(value);
        }
    }

    /// Understands what has been learnt: the names that are free, and the kinds that the texts name.
    ///
    /// `kind_of` gives the kind of definitions that have all the names of a list, those of a field being told.
    pub fn settle(
        &mut self,
        name: &str,
        kind_of: &impl Fn(&str, &BTreeSet<String>) -> Option<DefinitionKind>,
    ) {
        if !self.has_too_many_texts && !self.texts.is_empty() {
            self.names = kind_of(name, &self.texts);
        }
        if self.has_free_names() {
            let mut any = Self::default();
            for known in self.fields.values() {
                any.add(known);
            }
            any.settle(name, kind_of);
            self.any_field = Some(Box::new(any));
        }
        for (name, known) in &mut self.fields {
            known.settle(name, kind_of);
        }
        if let Some(items) = &mut self.items {
            items.settle(name, kind_of);
        }
        let Some((field, sorts)) = &mut self.variants else {
            return;
        };
        for known in sorts.values_mut() {
            known.settle(name, kind_of);
            // What tells the sort of a table names no definition, whatever some of them are called.
            if let Some(told) = known.fields.get_mut(field) {
                told.names = None;
            }
        }
        if let Some(told) = self.fields.get_mut(field) {
            told.names = None;
        }
    }

    /// What is known of a field of a table that is there.
    #[must_use]
    pub fn field(&self, table: Option<&Table>, name: &str) -> Option<&Self> {
        let of_its_sort = self.sort(table).and_then(|known| known.fields.get(name));
        of_its_sort
            .or_else(|| self.fields.get(name))
            .or(self.any_field.as_deref())
    }

    /// What is known of the tables of the same sort as one.
    #[must_use]
    pub fn sort(&self, table: Option<&Table>) -> Option<&Self> {
        let (field, sorts) = self.variants.as_ref()?;
        sorts.get(table?.get(field)?.as_str()?)
    }

    /// The fields that a table that is there can have besides its own.
    #[must_use]
    pub fn missing_fields(&self, table: &Table) -> Vec<&str> {
        if self.any_field.is_some() {
            return Vec::new();
        }
        let known = self.sort(Some(table)).unwrap_or(self);
        let names = known.fields.keys().map(String::as_str);
        names.filter(|name| !table.contains_key(*name)).collect()
    }

    /// Whether there are only numbers without anything after the point.
    #[must_use]
    pub fn is_whole(&self) -> bool {
        self.shapes.contains(&ValueShape::Whole) && !self.shapes.contains(&ValueShape::Decimal)
    }

    fn count(&mut self, number: f64) {
        let [least, most] = self.range.unwrap_or([number; 2]);
        self.range = Some([least.min(number), most.max(number)]);
    }

    fn remember(&mut self, text: &str) {
        if self.has_too_many_texts {
            return;
        }
        if !self.texts.contains(text) {
            self.texts.insert(text.to_owned());
        }
        if self.texts.len() > MOST_TEXTS {
            self.has_too_many_texts = true;
            self.texts.clear();
        }
    }

    fn has_free_names(&self) -> bool {
        let shown: usize = self.fields.values().map(|known| known.uses).sum();
        let places = self.fields.len() * self.uses;
        self.fields.len() >= FEWEST_FREE_NAMES
            && self.variants.is_none()
            && (shown as f64) < places as f64 * FREE_SHARE
    }

    /// Learns everything that something else has learnt.
    fn add(&mut self, other: &Self) {
        self.uses += other.uses;
        self.shapes.extend(&other.shapes);
        if self.example.is_none() {
            self.example.clone_from(&other.example);
        }
        for number in other.range.into_iter().flatten() {
            self.count(number);
        }
        self.has_too_many_texts |= other.has_too_many_texts;
        other.texts.iter().for_each(|text| self.remember(text));
        for (name, known) in &other.fields {
            self.fields.entry(name.clone()).or_default().add(known);
        }
        if let Some(items) = &other.items {
            self.items.get_or_insert_default().add(items);
        }
        if let Some((field, sorts)) = &other.variants {
            let (_, own) = self
                .variants
                .get_or_insert_with(|| (field.clone(), BTreeMap::new()));
            for (sort, known) in sorts {
                own.entry(sort.clone()).or_default().add(known);
            }
        }
    }
}
