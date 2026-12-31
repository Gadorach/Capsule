use capsule_content::definition::DefinitionKind;
use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::DefinitionKey;
use capsule_script::engine::DescribedFunctions as _;
use rhai::{Array, Dynamic, Engine};

use super::ScreenState;
use super::failure::{Outcome, failure};
use crate::board::Shared;
use crate::shelf::SeenDefinitions;

/// The definitions of a kind, which a script reads by their identifiers.
#[derive(Debug, Clone)]
struct Definitions {
    kind: DefinitionKind,
    seen: SeenDefinitions,
}

/// No family of definitions has this name.
#[derive(Debug, thiserror::Error)]
#[error("there are no definitions named `{name}`")]
struct UnknownKind {
    name: String,
}

/// Gives the scripts what they need to read the content of the game.
pub(super) fn register(engine: &mut Engine) {
    engine
        .register_type_with_name::<Definitions>("Definitions")
        .describe_fn("definitions", ["screen", "kind"], "The definitions of a family, by the name of its folder.\nOne is read by its identifier, such as `screen.definitions(\"tables\").choice_menu`.", |screen: &mut Shared<ScreenState>, name: &str| {
            let kind = DefinitionKind::ALL.into_iter().find(|kind| kind.folder() == name);
            let kind = kind.ok_or_else(|| {
                failure(UnknownKind {
                    name: name.to_owned(),
                })
            })?;
            Outcome::Ok(Definitions {
                kind,
                seen: screen.lock().definitions.clone(),
            })
        })
        .describe_fn("look_alike", ["screen", "commander"], "The number of the commander of the disc whose pictures and voice one of a mod has, or nothing.", |screen: &mut Shared<ScreenState>, commander: &str| {
            let commander: DefinitionId = commander.parse().map_err(failure)?;
            let number = screen.lock().definitions.library().look_alike(&commander);
            Outcome::Ok(number.map_or(Dynamic::UNIT, Dynamic::from_int))
        })
        .describe_get("ids", "The identifiers of the family, in order.", |definitions: &mut Definitions| definitions.ids())
        .describe_fn("contains", ["definitions", "id"], "Whether the family has a definition.", |definitions: &mut Definitions, id: &str| {
            definitions.get(id).map(|definition| !definition.is_unit())
        })
        .describe_index(["definitions", "id"], "A definition by its identifier, or nothing when it does not exist.", |definitions: &mut Definitions, id: &str| definitions.get(id));
}

impl Definitions {
    /// The identifiers, in order.
    fn ids(&self) -> Array {
        let known = self.seen.library().tables.definitions().keys();
        known
            .filter(|key| key.kind == self.kind)
            .map(|key| key.id.as_str().into())
            .collect()
    }

    /// A definition, or nothing when it does not exist.
    fn get(&self, id: &str) -> Outcome<Dynamic> {
        let id: DefinitionId = id.parse().map_err(failure)?;
        let key = DefinitionKey { kind: self.kind, id };
        let definition = self.seen.get(&key).map_err(failure)?;
        Ok(definition.unwrap_or(Dynamic::UNIT))
    }
}
