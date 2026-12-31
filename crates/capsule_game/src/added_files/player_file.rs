use std::fs;
use std::path::Path;

use capsule_disc::container::{PzzContainer, decompress};
use capsule_model::interchange::NamedScene;
use capsule_model::scene::SceneFile;
use capsule_model::source::{Decode as _, NeighbourError, Neighbours, SourceFile};

use crate::editor::EditorError;

/// End of the name of the models of the game, once they are out of what holds them.
const GAME_EXTENSION: &str = "arc";

/// A model of the player, out of the container of the game that it can be in.
#[derive(Debug)]
pub struct PlayerFile<'a> {
    path: &'a Path,
    /// What the file of the model holds.
    pub content: Vec<u8>,
    /// End of its name, which tells its format.
    pub extension: String,
}

/// The files beside a model of the player.
#[derive(Debug)]
struct FolderFiles<'a>(&'a Path);

impl Neighbours for FolderFiles<'_> {
    fn read(&self, name: &str) -> Result<Vec<u8>, NeighbourError> {
        Ok(fs::read(self.0.join(name))?)
    }
}

impl<'a> PlayerFile<'a> {
    /// Reads a file, whose model is the first one that has a surface when it holds several.
    pub fn read(path: &'a Path) -> Result<Self, EditorError> {
        let content = fs::read(path).map_err(|source| EditorError::Copy {
            path: path.to_owned(),
            source,
        })?;
        let extension = path.extension().unwrap_or_default();
        let extension = extension.to_string_lossy().to_lowercase();
        Ok(match game_model(&content) {
            Some(content) => Self {
                path,
                content,
                extension: GAME_EXTENSION.to_owned(),
            },
            None => Self {
                path,
                content,
                extension,
            },
        })
    }

    /// Whether the file needs no other one.
    pub fn is_whole(&self) -> bool {
        NamedScene::read(&SourceFile::alone(&self.content)).is_ok()
    }

    /// Reads the model, with the files it names.
    pub fn scene(&self) -> Result<NamedScene, EditorError> {
        let folder = self.path.parent().unwrap_or(Path::new(""));
        let file = SourceFile {
            content: &self.content,
            neighbours: &FolderFiles(folder),
            edits: &[],
        };
        NamedScene::read(&file).map_err(|source| EditorError::Scene {
            path: self.path.to_owned(),
            source: Box::new(source),
        })
    }
}

/// The model of a compressed file of the game, or the first one of a container.
fn game_model(content: &[u8]) -> Option<Vec<u8>> {
    if SourceFile::is_marked(content) || has_surfaces(content) {
        return None;
    }
    if let Ok(container) = PzzContainer::parse(content.to_vec()) {
        let files = (0..container.len()).filter_map(|index| container.file(index).ok());
        let mut files = files.map(|file| file.into_owned());
        return files.find(|file| has_surfaces(file));
    }
    decompress(content).ok().filter(|file| has_surfaces(file))
}

fn has_surfaces(content: &[u8]) -> bool {
    let scene = SceneFile::decode(&SourceFile::alone(content));
    scene.is_ok_and(|scene| !scene.model.meshes.is_empty())
}
