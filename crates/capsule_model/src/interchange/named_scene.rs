use std::collections::BTreeSet;

use super::archive::NamedArchive;
use super::{ExportError, NamedMovement, SceneExport, SceneFormat, SceneNames};
use crate::DecodeError;
use crate::exchange::ExchangeScene;
use crate::scene::SceneFile;
use crate::source::{Decode, SourceFile};

/// A scene as a file has it, with the names of what it is made of.
///
/// The files of the disc have no name.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NamedScene {
    /// The format of the file, unless it is one of the disc.
    pub format: Option<SceneFormat>,
    /// The scene.
    pub scene: SceneFile,
    /// The names of what it is made of.
    pub names: SceneNames,
    /// The names each movement of each piece is known by, the most exact one first.
    pub movements: Vec<Vec<Vec<String>>>,
}

impl NamedScene {
    /// Reads a scene, whichever format it has.
    ///
    /// # Errors
    /// Fails when the file or one it names is missing or damaged.
    pub fn read(file: &SourceFile<'_>) -> Result<Self, DecodeError> {
        let Some(exchange) = ExchangeScene::read(file)? else {
            if let Some(archive) = NamedArchive::read(file.content)? {
                let movements = archive.movements.into_iter();
                let movements = movements.map(|names| names.into_iter().map(|name| vec![name]).collect());
                return Ok(Self {
                    format: Some(SceneFormat::Arc),
                    scene: archive.scene,
                    names: archive.names,
                    movements: movements.collect(),
                });
            }
            return Ok(Self {
                scene: SceneFile::decode(file)?,
                ..Self::default()
            });
        };
        let (names, movements) = exchange.names();
        Ok(Self {
            format: ExchangeScene::format(file.content),
            scene: exchange.scene_file(file)?,
            names,
            movements,
        })
    }

    /// Writes the scene and its movements as a file in one piece.
    ///
    /// # Errors
    /// Fails when an image or the scene is too large for the format.
    pub fn write(&self, format: SceneFormat) -> Result<Vec<u8>, ExportError> {
        let name = |piece: usize, movement: usize| {
            // The last name is the one a person has given.
            let names = self.movements.get(piece).and_then(|names| names.get(movement));
            let name = names.and_then(|names| names.last().cloned());
            name.unwrap_or_else(|| format!("part{piece}_movement{movement}"))
        };
        let pieces = self.scene.pieces.iter().enumerate();
        let movements = pieces.flat_map(|(piece, scene)| {
            let animations = scene.animations.iter().enumerate();
            animations.map(move |(movement, animation)| NamedMovement {
                name: name(piece, movement),
                piece,
                animation,
            })
        });
        let export = SceneExport {
            scene: &self.scene,
            names: &self.names,
            movements: &movements.collect::<Vec<_>>(),
            left_out: &BTreeSet::new(),
        };
        export.write(format)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use glam::{Affine3A, Vec3};

    use super::*;
    use crate::animation::{Interpolation, JointTracks, Keyframe};
    use crate::scene::{PieceAnimation, ScenePiece};
    use crate::skeleton::{Joint, Skeleton};

    #[test]
    fn a_scene_keeps_its_names_when_it_is_written() {
        let joint = Joint {
            parent: None,
            part: 0,
            translation: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        let skeleton = Arc::new(Skeleton {
            joints: vec![joint],
            slots: vec![0],
        });
        let key = |frame, value| Keyframe {
            frame,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Linear,
        };
        let mut tracks = JointTracks::default();
        tracks.translation.axes[0].keys = vec![key(0.0, 0.0), key(10.0, 5.0)];
        let nod = PieceAnimation {
            length: 10.0,
            joints: BTreeMap::from([(0, tracks)]),
            ..PieceAnimation::default()
        };
        let mut scene = NamedScene::default();
        scene.scene.model.part_count = 1;
        scene.scene.model.skeleton = Arc::clone(&skeleton);
        scene.scene.pieces.push(ScenePiece {
            skeleton,
            animations: vec![nod],
            ..ScenePiece::default()
        });
        scene.names.joints = vec!["hips".to_owned()];
        scene.movements = vec![vec![vec!["0".to_owned(), "nod".to_owned()]]];
        for format in [SceneFormat::Glb, SceneFormat::Fbx, SceneFormat::Arc] {
            let file = scene.write(format).expect("a file");
            let read = NamedScene::read(&SourceFile::alone(&file)).expect("a valid file");
            assert_eq!(read.names.joints, ["hips"]);
            assert_eq!(read.movements[0][0].last().map(String::as_str), Some("nod"));
        }
    }
}
