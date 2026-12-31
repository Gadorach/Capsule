use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::LayerError;
use capsule_content::library::LibraryError;
use tracing::warn;

use super::SessionSource;

/// Makes something with the content, without the mods that prevent it.
///
/// They stay on in what the player has chosen: what one of them completes can be there the next time, such as what comes from the server.
///
/// # Errors
/// Fails when what prevents it is not a mod.
pub(super) fn load_without_faulty_mods<T>(
    mut source: SessionSource,
    load: impl Fn(SessionSource) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    loop {
        let error = match load(source.clone()) {
            Ok(loaded) => return Ok(loaded),
            Err(error) => error,
        };
        let Some(id) = faulty_mod(&error) else {
            return Err(error);
        };
        let choices = &mut source.settings.content.modifications;
        if choices.insert(id.clone(), false) == Some(false) {
            return Err(error);
        }
        warn!(%id, "the content is read without a mod that is not valid: {error:?}");
    }
}

/// The last mod that has completed the definition that cannot be read.
fn faulty_mod(error: &anyhow::Error) -> Option<DefinitionId> {
    let layer = match error.downcast_ref()? {
        LibraryError::InvalidDefinition { layers, .. } => layers.last()?,
        LibraryError::Layer(
            LayerError::MissingBase { layer, .. } | LayerError::InvalidBase { layer, .. },
        ) => layer,
        _ => return None,
    };
    layer.parse().ok()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use anyhow::bail;
    use capsule_content::definition::DefinitionKind;
    use capsule_content::layer::{DefinitionKey, typed_table};

    use super::*;
    use crate::settings::PlayerSettings;

    fn source() -> SessionSource {
        SessionSource {
            disc: "game.iso".into(),
            settings: PlayerSettings::default(),
            carried: Vec::new(),
        }
    }

    /// What the library says of a mission whose stage is missing.
    fn incomplete(layer: &str) -> anyhow::Error {
        let error = typed_table::<PlayerNames>(toml::Table::new()).expect_err("a missing field");
        LibraryError::InvalidDefinition {
            key: DefinitionKey {
                kind: DefinitionKind::Mission,
                id: "duel".parse().expect("a valid name"),
            },
            layers: vec![layer.to_owned()],
            field: error.field,
            source: Box::new(error.source),
        }
        .into()
    }

    #[derive(Debug, serde::Deserialize)]
    struct PlayerNames {
        #[serde(rename = "stage")]
        _stage: String,
    }

    #[test]
    fn a_mod_that_is_not_valid_is_left_out() {
        let id: DefinitionId = "changes".parse().expect("a valid name");
        let loaded = load_without_faulty_mods(source(), |source| {
            let choices = source.settings.content.modifications;
            (choices.get(&id) == Some(&false))
                .then_some(choices)
                .ok_or_else(|| incomplete("changes"))
        });
        assert_eq!(loaded.expect("the rest of the content").len(), 1);
    }

    #[test]
    fn a_mod_based_on_what_is_not_there_is_left_out() {
        let id: DefinitionId = "changes".parse().expect("a valid name");
        let loaded = load_without_faulty_mods(source(), |source| {
            let is_out = source.settings.content.modifications.get(&id) == Some(&false);
            is_out.then_some(()).ok_or_else(|| {
                let error = LayerError::MissingBase {
                    key: DefinitionKey {
                        kind: DefinitionKind::Dye,
                        id: "emerald".parse().expect("a valid name"),
                    },
                    layer: "changes".to_owned(),
                    base: "g_blue".to_owned(),
                };
                LibraryError::from(error).into()
            })
        });
        assert!(loaded.is_ok());
    }

    #[test]
    fn what_is_not_the_fault_of_a_mod_is_told() {
        let tries = Cell::new(0);
        let count = || tries.set(tries.get() + 1);
        let refused = load_without_faulty_mods(source(), |_| -> anyhow::Result<()> {
            count();
            bail!("no disc")
        });
        assert!(refused.is_err() && tries.get() == 1);
        let refused = load_without_faulty_mods(source(), |_| -> anyhow::Result<()> {
            count();
            Err(incomplete("game"))
        });
        assert!(refused.is_err() && tries.get() == 3);
    }
}
