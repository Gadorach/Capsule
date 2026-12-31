use std::collections::{BTreeMap, BTreeSet};

use capsule_content::asset::{AssetName, AssetReference};
use capsule_content::definition::borg::BorgDefinition;
use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{DefinitionKind, StageDefinition};
use capsule_content::library::ContentLibrary;
use tracing::warn;

use super::{CatalogueChoice, ClipUses, ModelEntry, ModelFigure, ModelKind, ModelVariant};
use crate::interface::InterfaceTexts;

/// Part of the model of a borg that is its body.
const BODY: usize = 0;
/// Endings of the names of the files that hold a model and nothing else.
const MODEL_ENDINGS: [&str; 2] = [".arc", ".arz"];
/// Those of the models that only a mod has.
const MOD_ENDINGS: [&str; 4] = [".glb", ".gltf", ".fbx", ".arc"];

/// Every model the game knows.
#[derive(Debug, Clone, Default)]
pub struct ModelCatalogue {
    /// The models, sorted by what they are for and by name.
    pub entries: Vec<ModelEntry>,
}

impl ModelCatalogue {
    /// Lists the models that the definitions name, those of the mods included, then the other files of the mods and of the disc.
    ///
    /// What only the mods in memory have is left out.
    pub fn new(library: &ContentLibrary, texts: &InterfaceTexts) -> Self {
        let borgs = library.borgs.iter();
        let mut entries: Vec<_> = borgs
            .filter(|(id, borg)| {
                !borg.appearances.is_empty() && !library.is_carried(DefinitionKind::Borg, id)
            })
            .map(|(id, borg)| borg_entry(id, borg, texts))
            .collect();
        let stages = library.stages.iter();
        entries.extend(stages.map(|(id, stage)| stage_entry(id, stage, texts)));
        entries.extend(scene_entries(
            ModelKind::Obstacle,
            library
                .obstacles
                .iter()
                .map(|(id, obstacle)| (id, &obstacle.scene)),
        ));
        let effects = library.effects.iter();
        let effects = effects.filter(|(id, _)| !library.is_carried(DefinitionKind::Effect, id));
        entries.extend(scene_entries(
            ModelKind::Effect,
            effects.filter_map(|(id, effect)| Some((id, effect.scene.as_ref()?))),
        ));
        let screens = library.screens.iter();
        entries.extend(scene_entries(
            ModelKind::Screen,
            screens.flat_map(|(id, screen)| screen.scenes.values().map(move |scene| (id, scene))),
        ));
        let named = |entries: &[ModelEntry]| -> BTreeSet<AssetName> {
            let variants = entries.iter().flat_map(|entry| &entry.variants);
            variants.map(|variant| variant.asset.file.clone()).collect()
        };
        let mut own = library.assets.modified_names().unwrap_or_else(|error| {
            let error = anyhow::Error::from(error);
            warn!("the models of the mods cannot be listed: {error:?}");
            BTreeSet::new()
        });
        own.retain(|name| !library.assets.is_carried(name));
        let of_disc = library.assets.disc_names();
        let of_disc = of_disc.filter_map(|name| AssetName::try_from(name.to_owned()).ok());
        for (kind, endings, names) in [
            (ModelKind::Mod, &MOD_ENDINGS[..], own),
            (ModelKind::File, &MODEL_ENDINGS[..], of_disc.collect()),
        ] {
            let known = named(&entries);
            let others = names.into_iter().filter(|name| {
                let is_model = endings.iter().any(|ending| name.as_str().ends_with(ending));
                is_model && !known.contains(name)
            });
            entries.extend(others.map(|name| file_entry(kind, AssetReference::whole(name), String::new())));
        }
        entries.sort_by_cached_key(|entry| (entry.kind, entry.name.to_lowercase(), entry.detail.clone()));
        Self { entries }
    }

    /// The models of a kind whose name, file or identifier has some words.
    pub fn found<'a>(
        &'a self,
        kind: ModelKind,
        wanted: &str,
    ) -> impl Iterator<Item = (usize, &'a ModelEntry)> {
        let words: Vec<_> = wanted
            .to_lowercase()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let entries = self.entries.iter().enumerate();
        entries.filter(move |(_, entry)| entry.kind == kind && words.iter().all(|word| entry.has(word)))
    }

    /// The file of a model.
    pub fn asset(&self, choice: CatalogueChoice) -> Option<&AssetReference> {
        let entry = self.entries.get(choice.entry)?;
        Some(&entry.variants.get(choice.variant)?.asset)
    }

    /// The model that has a name, an identifier or a file, and the position of its file among those of the model.
    /// Of the models that share a file, the one it is named after comes first.
    pub fn named(&self, name: &str) -> Option<CatalogueChoice> {
        let entries = self.entries.iter().enumerate();
        let own = entries
            .clone()
            .find(|(_, entry)| entry.detail == name || entry.name == name);
        let own = own.map(|(entry, _)| CatalogueChoice { entry, variant: 0 });
        own.or_else(|| {
            let sharing = entries.filter_map(|(position, entry)| {
                let mut variants = entry.variants.iter();
                let variant = variants.position(|variant| variant.file_name() == name)?;
                Some(CatalogueChoice {
                    entry: position,
                    variant,
                })
            });
            sharing.min_by_key(|choice| !self.entries[choice.entry].gives_its_name_to(name))
        })
    }
}

impl ModelEntry {
    /// Whether a file is named after its identifier.
    fn gives_its_name_to(&self, file: &str) -> bool {
        file.split_once('.').is_some_and(|(stem, _)| stem == self.detail)
    }

    /// Whether a word is in its name, its identifier or its files.
    fn has(&self, word: &str) -> bool {
        self.name.to_lowercase().contains(word)
            || self.detail.contains(word)
            || self
                .variants
                .iter()
                .any(|variant| variant.asset.file.as_str().contains(word))
    }
}

fn borg_entry(id: &DefinitionId, borg: &BorgDefinition, texts: &InterfaceTexts) -> ModelEntry {
    let held: Vec<_> = borg
        .parts
        .values()
        .filter(|part| !part.is_hidden && part.bearer.is_unit())
        .filter(|part| part.drawn.as_ref().is_none_or(|drawn| drawn.first_size() > 0.0))
        .map(|part| part.attachment(part.part))
        .collect();
    let mut variants: Vec<_> = borg
        .appearances
        .iter()
        .map(|(colour, asset)| ModelVariant {
            colour: Some(texts.colour(colour).to_owned()),
            asset: plain(asset),
        })
        .collect();
    let usual = borg
        .appearances
        .keys()
        .position(|colour| *colour == borg.default_colour);
    if let Some(usual) = usual {
        variants[..=usual].rotate_right(1);
    }
    let mut shown: Vec<_> = held.iter().map(|held| held.part).collect();
    shown.push(BODY);
    ModelEntry {
        kind: ModelKind::Borg,
        name: texts.definition(&borg.name, id).to_owned(),
        detail: id.to_string(),
        variants,
        figure: ModelFigure {
            animations: borg.animations.clone(),
            clips: ClipUses::of(&borg.clips, &borg.sequences, borg.animations.as_ref()),
            held,
            shown_parts: Some(shown),
        },
    }
}

fn stage_entry(id: &DefinitionId, stage: &StageDefinition, texts: &InterfaceTexts) -> ModelEntry {
    ModelEntry {
        name: texts.definition(&stage.name, id).to_owned(),
        figure: ModelFigure {
            shown_parts: (!stage.pieces.is_empty()).then(|| stage.pieces.clone()),
            ..ModelFigure::default()
        },
        ..file_entry(ModelKind::Stage, plain(&stage.model), id.to_string())
    }
}

/// An entry for each file among those that some definitions name, with the first definition that does.
fn scene_entries<'a>(
    kind: ModelKind,
    scenes: impl Iterator<Item = (&'a DefinitionId, &'a AssetReference)>,
) -> impl Iterator<Item = ModelEntry> {
    let mut files = BTreeMap::new();
    for (id, scene) in scenes {
        files.entry(plain(scene)).or_insert(id);
    }
    files
        .into_iter()
        .map(move |(file, id)| file_entry(kind, file, id.to_string()))
}

fn file_entry(kind: ModelKind, asset: AssetReference, detail: String) -> ModelEntry {
    let variant = ModelVariant { colour: None, asset };
    ModelEntry {
        kind,
        name: variant.file_name(),
        detail,
        variants: vec![variant],
        figure: ModelFigure::default(),
    }
}

/// The file itself, whatever changes its colours.
fn plain(asset: &AssetReference) -> AssetReference {
    AssetReference {
        dye: None,
        ..asset.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: ModelKind, name: &str, file: &str) -> ModelEntry {
        let asset = AssetReference::inside(AssetName::try_from(file.to_owned()).expect("a name"), 4);
        ModelEntry {
            name: name.to_owned(),
            ..file_entry(kind, asset, "pl0615".to_owned())
        }
    }

    #[test]
    fn a_model_is_found_by_any_of_its_words() {
        let catalogue = ModelCatalogue {
            entries: vec![
                entry(ModelKind::Borg, "G ROUGE", "pl0615.pzz"),
                entry(ModelKind::Stage, "Jardin", "st00.pzz"),
            ],
        };
        let found = |kind, wanted| {
            let found = catalogue.found(kind, wanted);
            found.map(|(position, _)| position).collect::<Vec<_>>()
        };
        assert_eq!(found(ModelKind::Borg, "rouge g"), [0]);
        assert_eq!(found(ModelKind::Borg, "0615"), [0]);
        assert!(found(ModelKind::Borg, "jardin").is_empty());
        assert_eq!(found(ModelKind::Stage, ""), [1]);
    }

    #[test]
    fn a_model_is_named_by_its_file_too() {
        let catalogue = ModelCatalogue {
            entries: vec![entry(ModelKind::Stage, "Jardin", "st00.pzz")],
        };
        assert!(catalogue.named("st00.pzz:4").is_some());
        assert!(catalogue.named("Jardin").is_some());
        assert!(catalogue.named("st00.pzz:5").is_none());
    }

    #[test]
    fn a_shared_file_names_the_model_it_is_named_after() {
        let copy = ModelEntry {
            detail: "g_blue".to_owned(),
            ..entry(ModelKind::Borg, "G BLEU", "pl0615.pzz")
        };
        let catalogue = ModelCatalogue {
            entries: vec![copy, entry(ModelKind::Borg, "G ROUGE", "pl0615.pzz")],
        };
        let named = |name| catalogue.named(name).map(|choice| choice.entry);
        assert_eq!(named("pl0615.pzz:4"), Some(1));
        assert_eq!(named("g_blue"), Some(0));
    }
}
