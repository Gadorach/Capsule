use capsule_content::definition::form::FormFile;
use capsule_content::layer::DefinitionKey;
use capsule_content::place::{FieldPlace, FieldStep};

/// Field that names a file where something else is told of it.
const FILE: &str = "file";

/// A file of the player that a definition is about to name.
#[derive(Debug, Clone, PartialEq)]
pub struct ContentQuestion {
    /// The definition.
    pub key: DefinitionKey,
    /// Where it names the file.
    pub place: FieldPlace,
    /// What the file has.
    pub file: FormFile,
    /// The fields beside this place that do not go with the file.
    pub without: Vec<String>,
}

impl ContentQuestion {
    /// The name that the copy of the file gets, which tells where it is named.
    pub fn stem(&self) -> String {
        let steps = self.place.0.iter().filter_map(|step| match step {
            FieldStep::Field(name) => (name != FILE).then(|| name.clone()),
            FieldStep::Item(position) => Some(position.to_string()),
        });
        let words = std::iter::once(self.key.id.to_string()).chain(steps);
        words.collect::<Vec<_>>().join("_")
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::definition::DefinitionKind;
    use capsule_content::layer::typed_text;

    use super::*;

    fn question(place: &str) -> ContentQuestion {
        ContentQuestion {
            key: DefinitionKey {
                kind: DefinitionKind::Sound,
                id: "crash".parse().expect("a name"),
            },
            place: place.parse().expect("a place"),
            file: typed_text("sort = 'sound'").expect("a file"),
            without: Vec::new(),
        }
    }

    #[test]
    fn each_place_has_its_own_file() {
        assert_eq!(question("file").stem(), "crash");
        assert_eq!(question("layers[1].file").stem(), "crash_layers_1");
        assert_eq!(question("floor").stem(), "crash_floor");
    }
}
