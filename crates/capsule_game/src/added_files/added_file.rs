use std::fs;
use std::path::Path;

use capsule_content::asset::AssetName;
use capsule_content::library::ContentLibrary;
use capsule_model::interchange::SceneFormat;
use capsule_modelling::exchange::ModelExportError;

use super::PlayerFile;
use crate::editor::{EditedMod, EditorError, identifier, read_picture};

/// Folder of the models of a mod.
const MODELS_FOLDER: &str = "models";
/// Folder of the pictures that a mod shows by themselves.
const PICTURES_FOLDER: &str = "pictures";

/// A file of the player that a mod has as a whole, and that the game has at once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedFile {
    /// Its name among the files of the mod.
    pub name: AssetName,
}

impl AddedFile {
    /// Puts a model of the player in a mod, under a name that nothing has.
    ///
    /// A file that needs others is written again in one piece.
    ///
    /// # Errors
    /// Fails when the file is not a model, or when the mod cannot be written.
    pub fn model(path: &Path, owner: &EditedMod, library: &ContentLibrary) -> Result<Self, EditorError> {
        let file = PlayerFile::read(path)?;
        let (content, extension) = if file.is_whole() {
            (file.content, file.extension)
        } else {
            let format = SceneFormat::default();
            let content = file.scene()?.write(format).map_err(ModelExportError::from)?;
            (content, format.extension().to_owned())
        };
        Self::add([MODELS_FOLDER, &stem(path), &extension], &content, owner, library)
    }

    /// Puts a picture of the player in a mod, under a name that nothing has, its sides having at most some number of
    /// pixels.
    ///
    /// # Errors
    /// Fails when the file is not a picture that can be shown, or when the mod cannot be written.
    pub fn picture(
        path: &Path,
        longest_side: usize,
        owner: &EditedMod,
        library: &ContentLibrary,
    ) -> Result<Self, EditorError> {
        read_picture(path, longest_side)?;
        let content = fs::read(path).map_err(|source| EditorError::Copy {
            path: path.to_owned(),
            source,
        })?;
        let extension = path.extension().unwrap_or_default().to_string_lossy();
        let extension = extension.to_lowercase();
        Self::add(
            [PICTURES_FOLDER, &stem(path), &extension],
            &content,
            owner,
            library,
        )
    }

    fn add(
        [folder, stem, extension]: [&str; 3],
        content: &[u8],
        owner: &EditedMod,
        library: &ContentLibrary,
    ) -> Result<Self, EditorError> {
        owner.make()?;
        let assets = owner.assets();
        let is_free =
            |name: &AssetName| Ok(!library.assets.contains(name) && !assets.join(name.as_str()).exists());
        let wanted = AssetName::try_from(format!("{folder}/{stem}.{extension}"))?;
        let name = owner.free_name(&wanted, is_free)?;
        let copy = assets.join(name.as_str());
        fs::create_dir_all(assets.join(folder))
            .and_then(|()| fs::write(&copy, content))
            .map_err(|source| EditorError::Copy { path: copy, source })?;
        library.assets.join(owner.asset_folder());
        Ok(Self { name })
    }
}

/// The name of a file without its extension, as the one of a file of a mod.
fn stem(path: &Path) -> String {
    let stem = path.file_stem().map(|stem| stem.to_string_lossy());
    identifier(&stem.unwrap_or_default())
}
