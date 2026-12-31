use super::{ExchangeJoints, ExchangeScene};
use crate::DecodeError;
use crate::scene::{PieceAnimation, SceneFile, ScenePiece};
use crate::source::SourceFile;

impl ExchangeScene {
    /// The file as a scene: each node at its top is a piece, with the movements that move it or what hangs from it.
    pub(crate) fn scene_file(&self, file: &SourceFile<'_>) -> Result<SceneFile, DecodeError> {
        let joints = ExchangeJoints::new(&self.nodes);
        let clips: Vec<_> = self
            .movements
            .iter()
            .map(|movement| movement.clip(&joints))
            .collect();
        let pieces = (0..joints.part_count).map(|part| {
            let mut piece = ScenePiece::of_part(&joints.joints, part);
            for clip in &clips {
                let tracks = clip.tracks.range(joints.of_part(part));
                let tracks = tracks.map(|(joint, tracks)| (joint - piece.first_joint, tracks.clone()));
                let animation = PieceAnimation {
                    length: clip.length,
                    joints: tracks.collect(),
                    ..PieceAnimation::default()
                };
                if !animation.joints.is_empty() {
                    piece.animations.push(animation);
                }
            }
            piece
        });
        Ok(SceneFile {
            pieces: pieces.collect(),
            camera: None,
            model: self.model(file)?,
        })
    }
}
