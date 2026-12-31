use std::collections::BTreeMap;

use capsule_content::layer::{BASE_FIELD, DefinitionKey, Layer, LayerStack, difference, removal};
use toml::{Table, Value};

use super::{BenchChange, BenchError, DefinitionState, History};
use capsule_content::place::{FieldPlace, FieldStep};

/// The definitions of a mod while they are being changed.
#[derive(Debug, Clone)]
pub struct Workbench {
    /// Every definition as it is without the mod.
    below: LayerStack,
    /// What the files of the mod have.
    saved: Layer,
    history: History<Layer>,
    /// What the definitions that the mod changes become.
    made: BTreeMap<DefinitionKey, Table>,
    /// The place that is being adjusted.
    adjusted: Option<(DefinitionKey, FieldPlace)>,
    /// How many times something has changed.
    revision: u64,
}

impl Workbench {
    /// Starts from what the files of a mod have, on top of all the other definitions.
    ///
    /// # Errors
    /// Fails when the mod completes a definition that does not exist.
    pub fn new(below: LayerStack, saved: Layer) -> Result<Self, BenchError> {
        let mut bench = Self {
            below,
            history: History::new(saved.clone()),
            saved,
            made: BTreeMap::new(),
            adjusted: None,
            revision: 0,
        };
        bench.made = bench.make(bench.draft())?;
        Ok(bench)
    }

    /// What the mod says of the definitions it changes.
    #[must_use]
    pub fn draft(&self) -> &Layer {
        self.history.current()
    }

    /// How many times something has changed, which tells whether what was made of the definitions is still good.
    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// What the files of the mod have.
    #[must_use]
    pub const fn saved(&self) -> &Layer {
        &self.saved
    }

    /// Whether the files of the mod have everything.
    #[must_use]
    pub fn is_saved(&self) -> bool {
        self.draft().definitions == self.saved.definitions
    }

    /// Takes note that the files of the mod have everything.
    pub fn mark_saved(&mut self) {
        self.saved = self.draft().clone();
        self.settle();
    }

    /// Every definition as it is without the mod.
    #[must_use]
    pub const fn below(&self) -> &LayerStack {
        &self.below
    }

    /// The names of all the definitions there are, those of the mod included.
    pub fn keys(&self) -> impl Iterator<Item = &DefinitionKey> {
        let below = self.below.definitions().keys();
        let below = below.filter(|key| self.state(key) != DefinitionState::Removed);
        let added = self.made.keys();
        below.chain(added.filter(|key| !self.below.definitions().contains_key(*key)))
    }

    /// What a definition has.
    #[must_use]
    pub fn table(&self, key: &DefinitionKey) -> Option<&Table> {
        match self.state(key) {
            DefinitionState::Removed => None,
            _ => self
                .made
                .get(key)
                .or_else(|| Some(&self.below.definitions().get(key)?.table)),
        }
    }

    /// What the mod does of a definition.
    #[must_use]
    pub fn state(&self, key: &DefinitionKey) -> DefinitionState {
        let is_below = self.below.definitions().contains_key(key);
        let is_there = self.made.contains_key(key);
        match (self.draft().definitions.contains_key(key), is_below) {
            (false, _) => DefinitionState::Untouched,
            (true, _) if !is_there => DefinitionState::Removed,
            (true, true) => DefinitionState::Changed,
            (true, false) => DefinitionState::Added,
        }
    }

    /// What a definition has at a place without what the mod says of it.
    ///
    /// # Errors
    /// Fails when the definition is a copy of one that does not exist.
    pub fn original(&self, key: &DefinitionKey, place: &FieldPlace) -> Result<Option<Value>, BenchError> {
        Ok(place.read(&self.start(self.draft(), key)?).cloned())
    }

    /// Whether the mod changes what a definition has at a place.
    ///
    /// # Errors
    /// Fails when the definition is a copy of one that does not exist.
    pub fn is_changed(&self, key: &DefinitionKey, place: &FieldPlace) -> Result<bool, BenchError> {
        let Some(own) = self.draft().definitions.get(key) else {
            return Ok(false);
        };
        let is_told = place.first_field().is_some_and(|field| own.contains_key(field));
        let now = || self.table(key).and_then(|table| place.read(table)).cloned();
        Ok(is_told && self.original(key, place)? != now())
    }

    /// Does several things in one step.
    ///
    /// Nothing changes when one of them cannot be done.
    ///
    /// # Errors
    /// Fails when a place cannot exist, or when a definition is a copy of one that does not exist.
    pub fn apply(&mut self, changes: &[BenchChange]) -> Result<(), BenchError> {
        let mut draft = self.draft().clone();
        for change in changes {
            self.change(&mut draft, change)?;
        }
        if draft == *self.draft() {
            return Ok(());
        }
        self.made = self.make(&draft)?;
        self.revision += 1;
        let adjusted = match changes {
            [change] => change
                .adjusted_place()
                .map(|place| (change.key().clone(), place.clone())),
            _ => None,
        };
        if adjusted.is_some() && adjusted == self.adjusted {
            self.history.replace(draft);
        } else {
            self.history.record(draft);
        }
        self.adjusted = adjusted;
        Ok(())
    }

    /// Ends the adjustment of a place: another value for it is another step.
    pub fn settle(&mut self) {
        self.adjusted = None;
    }

    /// Whether there is a step to undo.
    #[must_use]
    pub const fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    /// Whether there is a step to do again.
    #[must_use]
    pub const fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Undoes the last step, if there is one.
    ///
    /// # Errors
    /// Fails when the definitions cannot be put on top of the others.
    pub fn undo(&mut self) -> Result<(), BenchError> {
        self.settle();
        if self.history.undo() {
            self.made = self.make(self.draft())?;
            self.revision += 1;
        }
        Ok(())
    }

    /// Does the last step that was undone again, if there is one.
    ///
    /// # Errors
    /// Fails when the definitions cannot be put on top of the others.
    pub fn redo(&mut self) -> Result<(), BenchError> {
        self.settle();
        if self.history.redo() {
            self.made = self.make(self.draft())?;
            self.revision += 1;
        }
        Ok(())
    }

    /// What the definitions of a layer become on top of the others.
    fn make(&self, draft: &Layer) -> Result<BTreeMap<DefinitionKey, Table>, BenchError> {
        let mut made = BTreeMap::new();
        for key in draft.definitions.keys() {
            if let Some(definition) = self.below.preview(draft, key)? {
                made.insert(key.clone(), definition.table);
            }
        }
        Ok(made)
    }

    /// What a definition has before what a layer says of it, besides what it is a copy of.
    fn start(&self, draft: &Layer, key: &DefinitionKey) -> Result<Table, BenchError> {
        let own = draft.definitions.get(key);
        let Some(base) = own.and_then(|own| own.get(BASE_FIELD)) else {
            let below = self.below.definitions().get(key);
            return Ok(below.map(|below| below.table.clone()).unwrap_or_default());
        };
        let mut copy = draft.clone();
        let table = Table::from_iter([(BASE_FIELD.to_owned(), base.clone())]);
        copy.definitions.insert(key.clone(), table);
        let copy = self.below.preview(&copy, key)?;
        Ok(copy.map(|copy| copy.table).unwrap_or_default())
    }

    fn change(&self, draft: &mut Layer, change: &BenchChange) -> Result<(), BenchError> {
        let key = change.key();
        match change {
            BenchChange::Create { base, table, .. } => {
                let mut table = table.clone();
                if let Some(base) = base {
                    table.insert(BASE_FIELD.to_owned(), Value::String(base.to_string()));
                }
                draft.definitions.insert(key.clone(), table);
            }
            BenchChange::Forget { .. } => {
                draft.definitions.remove(key);
            }
            BenchChange::Remove { .. } => {
                if self.below.definitions().contains_key(key) {
                    draft.definitions.insert(key.clone(), removal());
                } else {
                    draft.definitions.remove(key);
                }
            }
            BenchChange::Set { place, value, .. } => {
                self.edit(draft, key, place, |table, _| place.write(table, value.clone()))?;
            }
            BenchChange::Take { place, .. } => {
                self.edit(draft, key, place, |table, _| place.take(table).is_some())?;
            }
            BenchChange::Reset { place, .. } => {
                self.edit(draft, key, place, |table, start| match place.read(start) {
                    Some(value) => place.write(table, value.clone()),
                    None => {
                        place.take(table);
                        true
                    }
                })?;
            }
            BenchChange::Insert { place, value, .. } => {
                self.edit(draft, key, place, |table, _| insert(table, place, value.clone()))?;
            }
            BenchChange::Move { place, to, .. } => {
                self.edit(draft, key, place, |table, _| {
                    let Some(value) = place.take(table) else {
                        return false;
                    };
                    let steps = place.0.split_last().map(|(_, way)| way.to_vec());
                    let target = FieldPlace(steps.unwrap_or_default()).item(*to);
                    insert(table, &target, value)
                })?;
            }
        }
        Ok(())
    }

    /// Changes what a definition becomes, and tells the layer what makes it so.
    ///
    /// `change` is given the definition and what it starts from, and tells whether the place can exist.
    fn edit(
        &self,
        draft: &mut Layer,
        key: &DefinitionKey,
        place: &FieldPlace,
        change: impl FnOnce(&mut Table, &Table) -> bool,
    ) -> Result<(), BenchError> {
        let start = self.start(draft, key)?;
        let before = self.below.preview(draft, key)?;
        let before = before.map(|before| before.table).unwrap_or_default();
        let mut after = before.clone();
        if !change(&mut after, &start) {
            return Err(BenchError::Place {
                key: key.clone(),
                place: place.clone(),
            });
        }
        let own = draft.definitions.entry(key.clone()).or_default();
        let mut wanted = difference(&start, &after);
        let gone = before.keys().filter(|field| !after.contains_key(*field));
        let fields = after.keys().chain(gone);
        let changed = fields.filter(|field| before.get(*field) != after.get(*field));
        for field in changed {
            match wanted.remove(field) {
                Some(value) => own.insert(field.clone(), value),
                None => own.remove(field),
            };
        }
        if own.is_empty() && self.below.definitions().contains_key(key) {
            draft.definitions.remove(key);
        }
        Ok(())
    }
}

/// Puts an item in a list, and tells whether the list can have it there.
fn insert(table: &mut Table, place: &FieldPlace, value: Value) -> bool {
    let Some((FieldStep::Item(position), way)) = place.0.split_last() else {
        return false;
    };
    let list = FieldPlace(way.to_vec());
    if list.read(table).is_none() {
        return place.write(table, value);
    }
    match list.read_mut(table) {
        Some(Value::Array(items)) if *position <= items.len() => {
            items.insert(*position, value);
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::DefinitionKind;

    use super::*;

    fn key(id: &str) -> DefinitionKey {
        DefinitionKey {
            kind: DefinitionKind::Borg,
            id: id.parse().expect("a name"),
        }
    }

    fn table(text: &str) -> Table {
        toml::from_str(text).expect("a table")
    }

    fn layer(definitions: &[(&str, &str)]) -> Layer {
        let mut layer = Layer::new("test".to_owned());
        let definitions = definitions.iter().map(|(id, text)| (key(id), table(text)));
        layer.definitions.extend(definitions);
        layer
    }

    fn bench(own: &[(&str, &str)]) -> Workbench {
        let mut below = LayerStack::default();
        let game = layer(&[
            (
                "red",
                "health = 200\nnames = ['a', 'b', 'c']\n[jump]\nspeed = 2\nticks = 3",
            ),
            ("tank", "health = 300"),
        ]);
        below.push(game).expect("definitions");
        Workbench::new(below, layer(own)).expect("a mod")
    }

    fn set(id: &str, place: &str, value: impl Into<Value>) -> BenchChange {
        BenchChange::Set {
            key: key(id),
            place: place.parse().expect("a place"),
            value: value.into(),
        }
    }

    fn own<'a>(bench: &'a Workbench, id: &str) -> Option<&'a Table> {
        bench.draft().definitions.get(&key(id))
    }

    #[test]
    fn a_mod_only_says_what_it_changes() {
        let mut bench = bench(&[]);
        assert_eq!(bench.state(&key("red")), DefinitionState::Untouched);
        bench.apply(&[set("red", "jump.speed", 4)]).expect("a change");
        assert_eq!(own(&bench, "red"), Some(&table("jump = { speed = 4 }")));
        assert_eq!(bench.state(&key("red")), DefinitionState::Changed);
        assert_eq!(
            bench.table(&key("red")).map(|red| red["jump"]["ticks"].clone()),
            Some(3.into())
        );
        let is_changed = |place: &str| {
            let place = place.parse().expect("a place");
            bench.is_changed(&key("red"), &place).expect("a definition")
        };
        assert!(is_changed("jump.speed") && !is_changed("jump.ticks") && !is_changed("health"));
        let place = "jump.speed".parse::<FieldPlace>().expect("a place");
        assert_eq!(
            bench.original(&key("red"), &place).expect("a value"),
            Some(2.into())
        );
        bench
            .apply(&[BenchChange::Reset {
                key: key("red"),
                place,
            }])
            .expect("a change");
        assert_eq!(own(&bench, "red"), None);
        assert!(bench.is_saved());
    }

    #[test]
    fn a_copy_only_says_what_it_does_not_share() {
        let mut bench = bench(&[]);
        let create = BenchChange::Create {
            key: key("blue"),
            base: Some("red".parse().expect("a name")),
            table: table("health = 150"),
        };
        bench
            .apply(&[create, set("blue", "jump.speed", 5)])
            .expect("a new one");
        assert_eq!(bench.state(&key("blue")), DefinitionState::Added);
        assert_eq!(
            own(&bench, "blue"),
            Some(&table("health = 150\nbased_on = 'red'\njump = { speed = 5 }"))
        );
        let blue = bench.table(&key("blue")).expect("a definition");
        assert_eq!(
            blue,
            &table("health = 150\nnames = ['a', 'b', 'c']\njump = { speed = 5, ticks = 3 }")
        );
        // The copy follows the one it comes from.
        bench.apply(&[set("red", "jump.ticks", 9)]).expect("a change");
        assert_eq!(
            bench.table(&key("blue")).expect("a definition")["jump"]["ticks"],
            9.into()
        );
        assert_eq!(bench.keys().count(), 3);
        bench.undo().and_then(|()| bench.undo()).expect("two steps");
        assert!(!bench.can_undo() && bench.is_saved() && bench.keys().count() == 2);
    }

    #[test]
    fn items_come_go_and_move() {
        let mut bench = bench(&[]);
        let place = |text: &str| text.parse::<FieldPlace>().expect("a place");
        let red = || key("red");
        bench
            .apply(&[
                BenchChange::Insert {
                    key: red(),
                    place: place("names[1]"),
                    value: "d".into(),
                },
                BenchChange::Move {
                    key: red(),
                    place: place("names[0]"),
                    to: 3,
                },
                BenchChange::Take {
                    key: red(),
                    place: place("names[1]"),
                },
            ])
            .expect("changes");
        assert_eq!(own(&bench, "red"), Some(&table("names = ['d', 'c', 'a']")));
        let missing = BenchChange::Move {
            key: red(),
            place: place("names[7]"),
            to: 0,
        };
        assert!(matches!(
            bench.apply(&[set("red", "health", 1), missing]),
            Err(BenchError::Place { .. })
        ));
        assert_eq!(own(&bench, "red"), Some(&table("names = ['d', 'c', 'a']")));
        bench.undo().expect("one step");
        assert!(bench.is_saved());
    }

    #[test]
    fn a_definition_can_go_away_and_come_back() {
        let mut bench = bench(&[("blue", "health = 1")]);
        bench
            .apply(&[
                BenchChange::Remove { key: key("tank") },
                BenchChange::Remove { key: key("blue") },
            ])
            .expect("changes");
        assert_eq!(bench.state(&key("tank")), DefinitionState::Removed);
        assert_eq!(bench.table(&key("tank")), None);
        assert_eq!(bench.state(&key("blue")), DefinitionState::Untouched);
        assert_eq!(bench.keys().collect::<Vec<_>>(), [&key("red")]);
        bench
            .apply(&[BenchChange::Forget { key: key("tank") }])
            .expect("a change");
        assert!(bench.table(&key("tank")).is_some());
    }

    #[test]
    fn a_value_that_is_looked_for_is_one_step() {
        let mut bench = bench(&[]);
        for health in 201..=205 {
            bench.apply(&[set("red", "health", health)]).expect("a change");
        }
        bench.settle();
        bench.apply(&[set("red", "health", 210)]).expect("a change");
        bench.undo().expect("a step");
        assert_eq!(own(&bench, "red"), Some(&table("health = 205")));
        bench.mark_saved();
        bench.undo().expect("a step");
        assert!(own(&bench, "red").is_none() && !bench.is_saved());
        bench.redo().expect("a step");
        assert!(bench.is_saved());
    }

    #[test]
    fn what_was_written_by_hand_stays_as_it_is() {
        let mut bench = bench(&[("red", "health = 200\nnames = { add = ['d'] }")]);
        bench.apply(&[set("red", "jump.speed", 1)]).expect("a change");
        assert_eq!(
            own(&bench, "red"),
            Some(&table(
                "health = 200\nnames = { add = ['d'] }\njump = { speed = 1 }"
            ))
        );
    }
}
