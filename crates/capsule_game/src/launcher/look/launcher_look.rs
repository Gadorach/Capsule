use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::{DefinitionKind, LetteringDefinition};
use capsule_content::library::{ContentLibrary, ContentPaths};
use capsule_model::model::Model;
use capsule_model::source::{Decode, SourceFile};
use capsule_model::texture::TextureImage;
use serde::de::DeserializeOwned;

use super::{LauncherLookError, LauncherSizes, LookShape, WindowLook};

const WINDOW_TABLE: &str = "window_look.toml";
const LAUNCHER_TABLE: &str = "launcher_look.toml";
const SHAPES_FILE: &str = "window_shapes.glb";
const LOGO_FILE: &str = "capsule_logo.png";

/// How what comes before the game is drawn.
#[derive(Debug, Clone)]
pub struct LauncherLook {
    /// What it has in common with the menus on the whole window.
    pub window: WindowLook,
    /// Its own sizes.
    pub sizes: LauncherSizes,
    /// A gear.
    pub gear: LookShape,
    /// The cross of a screw.
    pub cross: LookShape,
    /// The name of the game.
    pub logo: TextureImage,
    /// The letters, by the name of what they are for.
    pub letterings: BTreeMap<DefinitionId, LetteringDefinition>,
    /// Folder of the files of the fonts.
    pub assets: PathBuf,
}

impl LauncherLook {
    /// Reads the look in the files shipped with the game.
    ///
    /// # Errors
    /// Fails when one of them is missing or not valid.
    pub fn read(content: &Path) -> Result<Self, LauncherLookError> {
        let tables = ContentPaths::definitions_of(content).join(DefinitionKind::Table.folder());
        let assets = ContentPaths::assets_of(content);
        let window: WindowLook = read_table(tables.join(WINDOW_TABLE))?;
        let path = assets.join(SHAPES_FILE);
        let shapes: Model = read_asset(&path)?;
        let shape = |place: usize| {
            let mesh = shapes.meshes.get(place).map(LookShape::from);
            mesh.ok_or_else(|| LauncherLookError::MissingShape {
                path: path.clone(),
                place,
            })
        };
        let sizes: LauncherSizes = read_table(tables.join(LAUNCHER_TABLE))?;
        let letterings = ContentLibrary::shipped_letterings(content)?;
        for lettering in sizes.letterings() {
            if !letterings.contains_key(&lettering.style) {
                let style = lettering.style.clone();
                return Err(LauncherLookError::UnknownLettering { style });
            }
        }
        Ok(Self {
            gear: shape(window.shapes.gear)?,
            cross: shape(window.shapes.cross)?,
            logo: read_asset(&assets.join(LOGO_FILE))?,
            sizes,
            letterings,
            window,
            assets,
        })
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>, LauncherLookError> {
    fs::read(path).map_err(|source| LauncherLookError::Unreadable {
        path: path.to_owned(),
        source,
    })
}

fn read_asset<T: Decode>(path: &Path) -> Result<T, LauncherLookError> {
    T::decode(&SourceFile::alone(&read_file(path)?)).map_err(|source| LauncherLookError::InvalidAsset {
        path: path.to_owned(),
        source,
    })
}

fn read_table<T: DeserializeOwned>(path: PathBuf) -> Result<T, LauncherLookError> {
    let table = toml::from_slice(&read_file(&path)?);
    table.map_err(|source| LauncherLookError::InvalidTable {
        path,
        source: Box::new(source),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_look_of_the_game_is_whole() {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let look = LauncherLook::read(&content).expect("a valid look");
        assert!(!look.window.backdrop.is_empty());
        for shape in [&look.gear, &look.cross] {
            let farthest = shape
                .corners
                .iter()
                .map(|corner| corner.length())
                .fold(0.0, f32::max);
            assert!((0.9..1.5).contains(&farthest), "{farthest}");
            assert!(!shape.rim.is_empty());
        }
    }
}
