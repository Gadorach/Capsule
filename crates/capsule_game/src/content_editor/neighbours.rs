use capsule_authoring::bench::{BenchChange, Workbench};
use capsule_content::layer::DefinitionKey;
use capsule_content::place::FieldPlace;

/// The fields beside a place that only go with what it had.
#[derive(Debug, Clone, Copy)]
pub struct Neighbours<'a> {
    /// The definition.
    pub key: &'a DefinitionKey,
    /// The place.
    pub place: &'a FieldPlace,
    /// Names of the fields.
    pub names: &'a [String],
}

impl Neighbours<'_> {
    /// What takes those that are there away.
    pub fn take(&self, bench: &Workbench) -> Vec<BenchChange> {
        let table = bench.table(self.key);
        let there = self
            .places()
            .filter(|place| table.is_some_and(|table| place.read(table).is_some()));
        let taken = there.map(|place| BenchChange::Take {
            key: self.key.clone(),
            place,
        });
        taken.collect()
    }

    /// What puts them back as they are without the mod.
    pub fn reset(&self) -> Vec<BenchChange> {
        let back = self.places().map(|place| BenchChange::Reset {
            key: self.key.clone(),
            place,
        });
        back.collect()
    }

    fn places(&self) -> impl Iterator<Item = FieldPlace> {
        self.names.iter().map(|name| self.place.beside(name))
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::DefinitionKind;
    use capsule_content::layer::{Layer, LayerStack};
    use toml::Value;

    use super::*;

    #[test]
    fn what_goes_with_a_name_goes_and_comes_back() {
        let key = DefinitionKey {
            kind: DefinitionKind::Borg,
            id: "red".parse().expect("a name"),
        };
        let mut game = Layer::new("game".to_owned());
        let red = toml::from_str("name = 'Red'\npicture = 'red.png'").expect("a table");
        game.definitions.insert(key.clone(), red);
        let mut below = LayerStack::default();
        below.push(game).expect("definitions");
        let mut bench = Workbench::new(below, Layer::new("mine".to_owned())).expect("a mod");
        let place = "name".parse().expect("a place");
        let names = ["picture".to_owned(), "sign".to_owned()];
        let neighbours = Neighbours {
            key: &key,
            place: &place,
            names: &names,
        };

        let taken = neighbours.take(&bench);
        assert_eq!(taken.len(), 1);
        bench.apply(&taken).expect("a field that is there");
        assert_eq!(bench.table(&key).expect("a borg").get("picture"), None);

        bench
            .apply(&neighbours.reset())
            .expect("fields that can be there");
        let red = bench.table(&key).expect("a borg");
        assert_eq!(red.get("picture").and_then(Value::as_str), Some("red.png"));
        assert_eq!(red.get("sign"), None);
    }
}
