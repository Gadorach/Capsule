use capsule_content::asset::{AssetEdit, AssetError, AssetReference};
use capsule_content::library::ContentLibrary;
use capsule_model::animation::AnimationSet;
use capsule_modelling::document::NamedClip;

use crate::model_editor::catalogue::ModelFigure;

/// Reads the movements of the body of a model from their file, with some changes and the names the game gives them.
///
/// # Errors
/// Fails when the file or what changes it cannot be used.
pub fn read_clips(
    library: &ContentLibrary,
    figure: &ModelFigure,
    file: &AssetReference,
    edits: &[AssetEdit],
) -> Result<Vec<NamedClip>, AssetError> {
    let AnimationSet { clips, names } = library.assets.decode_edited(file, edits)?;
    let own = |key| {
        let mut names = names.iter();
        names.find(|(_, named)| **named == key).map(|(name, _)| name)
    };
    let clips = clips.into_iter().map(|(key, clip)| NamedClip {
        key,
        name: own(key).or_else(|| figure.clips.name(key)).cloned(),
        clip,
    });
    Ok(clips.collect())
}
