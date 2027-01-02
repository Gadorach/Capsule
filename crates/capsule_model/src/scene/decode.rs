use super::animation_decoder::{AnimationDecoder, Branch};
use super::{PictureAnchor, SceneCamera, SceneFile, ScenePiece, ScenePlaces};
use crate::DecodeError;
use crate::exchange::ExchangeScene;
use crate::hsd::Archive;
use crate::model::ModelDecoder;
use crate::skeleton::JOINT_FLAGS;
use crate::source::{Decode, SourceFile};
use crate::texture::{PictureFile, TextureImage};

/// Pixels of a picture that are as large as a unit.
const PICTURE_DENSITY: f32 = 1.0;

pub(super) const SET_ROOT: usize = 0x00;
pub(super) const SET_MOVEMENTS: usize = 0x04;
pub(super) const SET_MATERIALS: usize = 0x08;
pub(super) const SET_SHAPES: usize = 0x0c;

pub(crate) const JOINT_HIDDEN: u32 = 1 << 4;
const JOINT_FACING_MASK: u32 = 0xe00;

impl Decode for SceneFile {
    /// Decodes a scene file, a file of pictures from the disc, or a picture any program can show.
    fn decode(file: &SourceFile<'_>) -> Result<Self, DecodeError> {
        let mut scene = decode_whole(file)?;
        for (position, edit) in file.edits.iter().enumerate() {
            edit.apply(&mut scene)
                .map_err(|source| DecodeError::Edit { position, source })?;
        }
        Ok(scene)
    }
}

impl SceneFile {
    /// Decode a read-only scene with local texture numbers shared across
    /// surfaces and animation keys. Do not apply edits by original index.
    ///
    /// # Errors
    /// Fails if the scene or any of its pieces cannot be decoded.
    pub fn archive_shared_images(content: &[u8]) -> Result<Self, DecodeError> {
        let archive = Archive::whole(content)?;
        let mut model = ModelDecoder::shared_images(&archive)?;
        let pieces = (0..model.parts.len())
            .map(|part| decode_piece(&mut model, part))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            pieces,
            camera: SceneCamera::read(&archive, model.scene)?,
            model: model.finish()?,
        })
    }

    /// Reads selected pieces from a disc archive, without model edits.
    /// Piece and joint numbers are preserved. Other pieces are empty;
    /// materials, meshes and texture numbers are local to the selection.
    /// Repeated references to the same texels and palette share an image,
    /// including references from animated material keys.
    ///
    /// # Errors
    /// Fails when the archive or any selected piece cannot be decoded.
    pub fn archive_pieces(
        content: &[u8],
        pieces: &std::collections::BTreeSet<usize>,
    ) -> Result<Self, DecodeError> {
        let archive = Archive::whole(content)?;
        let mut model = ModelDecoder::selected(&archive, |part| pieces.contains(&part))?;
        let mut selected = vec![ScenePiece::default(); model.parts.len()];
        for &part in pieces {
            if let Some(piece) = selected.get_mut(part) {
                *piece = decode_piece(&mut model, part)?;
            }
        }
        Ok(Self {
            pieces: selected,
            camera: SceneCamera::read(&archive, model.scene)?,
            model: model.finish()?,
        })
    }
}

/// Decodes a scene as its file has it.
fn decode_whole(file: &SourceFile<'_>) -> Result<SceneFile, DecodeError> {
    if PictureFile::recognises(file.content) {
        return Ok(SceneFile::from_pictures(PictureFile::decode(file.content)?));
    }
    if TextureImage::recognises(file.content) {
        let picture = TextureImage::decode(file)?;
        return Ok(SceneFile::from_picture(
            picture,
            PICTURE_DENSITY,
            PictureAnchor::Corner,
        ));
    }
    if let Some(scene) = ExchangeScene::read(file)? {
        return scene.scene_file(file);
    }
    Ok(decode_archive(&Archive::whole(file.content)?)?.0)
}

/// Decodes a scene of the game, and tells where what it is made of is in its file.
pub(crate) fn decode_archive(archive: &Archive<'_>) -> Result<(SceneFile, ScenePlaces), DecodeError> {
    let mut model = ModelDecoder::new(archive)?;
    let pieces = (0..model.parts.len())
        .map(|part| decode_piece(&mut model, part))
        .collect::<Result<_, _>>()?;
    let places = ScenePlaces::of(&model);
    let scene = SceneFile {
        pieces,
        camera: SceneCamera::read(archive, model.scene)?,
        model: model.finish()?,
    };
    Ok((scene, places))
}

fn decode_piece(model: &mut ModelDecoder, part: usize) -> Result<ScenePiece, DecodeError> {
    let archive = model.archive;
    let set = model.parts[part];
    let mut piece = ScenePiece::of_part(&model.skeleton.joints, part);
    for index in 0..piece.skeleton.joints.len() {
        let place = model.skeleton.order[piece.first_joint + index];
        let flags = archive.data().u32(place + JOINT_FLAGS)?;
        if flags & JOINT_HIDDEN != 0 {
            piece.hidden_joints.push(index);
        }
        if flags & JOINT_FACING_MASK != 0 {
            piece.facing_joints.push(index);
        }
    }
    let Some(root) = archive.pointer(set + SET_ROOT) else {
        return Ok(piece);
    };
    let list = |field: usize| -> Vec<usize> {
        let list = archive.pointer(set + field).into_iter();
        list.flat_map(|list| archive.pointer_array(list)).collect()
    };
    let lists = [SET_MOVEMENTS, SET_MATERIALS, SET_SHAPES].map(list);
    let count = lists.iter().map(Vec::len).max().unwrap_or_default();
    for index in 0..count {
        let [movement, materials, shapes] = lists.each_ref().map(|list| list.get(index).copied());
        let branch = Branch {
            joint: root,
            movement,
            materials,
            shapes,
        };
        let mut decoder = AnimationDecoder { model: &mut *model };
        piece.animations.push(decoder.decode(branch)?);
    }
    Ok(piece)
}
