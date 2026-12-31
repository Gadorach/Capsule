use miniz_oxide::deflate::{CompressionLevel, compress_to_vec_zlib};
use miniz_oxide::inflate::{DecompressError, decompress_to_vec_zlib_with_limit};
use thiserror::Error;

use super::edit_arrays::EditArrays;
use super::joint_arrays::JointArrays;

/// What the file begins with.
const MARK: [u8; 4] = *b"CMEG";
/// The way the rest is written.
const VERSION: u32 = 3;
/// The way it was when the movements only changed the joints.
const JOINT_VERSION: u32 = 2;
/// The way it was when the triangles were alone.
const GEOMETRY_VERSION: u32 = 1;
/// Largest size of what the file holds, in bytes.
const LARGEST_SIZE: usize = 1 << 28;

/// Why a file does not hold the arrays of the changes of a model.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ArrayFileError {
    /// It is of another kind.
    #[error("the file does not hold the changes of a model")]
    Unknown,
    /// It has been written by another version of the game.
    #[error("the file is of the version {version}, and only those up to {VERSION} are known")]
    Version {
        /// The version.
        version: u32,
    },
    /// It cannot be expanded.
    #[error("the file is damaged")]
    Compression(#[source] DecompressError),
    /// It does not hold what it should.
    #[error("the changes are damaged")]
    Content(#[from] postcard::Error),
}

/// The arrays as a file.
pub(super) fn write_arrays(arrays: &EditArrays) -> Result<Vec<u8>, ArrayFileError> {
    let content = postcard::to_allocvec(arrays)?;
    let mut file = MARK.to_vec();
    file.extend(VERSION.to_le_bytes());
    file.extend(compress_to_vec_zlib(
        &content,
        CompressionLevel::DefaultLevel as u8,
    ));
    Ok(file)
}

/// The arrays that a file holds.
pub(super) fn read_arrays(file: &[u8]) -> Result<EditArrays, ArrayFileError> {
    let rest = file.strip_prefix(&MARK).ok_or(ArrayFileError::Unknown)?;
    let (version, rest) = rest.split_first_chunk().ok_or(ArrayFileError::Unknown)?;
    let version = u32::from_le_bytes(*version);
    if !(GEOMETRY_VERSION..=VERSION).contains(&version) {
        return Err(ArrayFileError::Version { version });
    }
    let content = decompress_to_vec_zlib_with_limit(rest, LARGEST_SIZE);
    let content = content.map_err(ArrayFileError::Compression)?;
    Ok(match version {
        GEOMETRY_VERSION => EditArrays {
            geometry: postcard::from_bytes(&content)?,
            ..EditArrays::default()
        },
        JOINT_VERSION => postcard::from_bytes::<JointArrays>(&content)?.into(),
        _ => postcard::from_bytes(&content)?,
    })
}

#[cfg(test)]
mod tests {
    use capsule_model::animation::{ChannelKind, ClipKey, JointChannel};
    use capsule_model::edit::{
        AddedVertex, Fingerprint, MaterialTrackPlace, ModelGeometry, MovementEdit, MovementOwner,
        SurfaceEdit, TrackEdit, TrackPlace, VertexShift,
    };
    use capsule_model::scene::{LayerProperty, MaterialChannel, MaterialProperty};
    use capsule_model::texture::TextureImage;
    use glam::Vec3;

    use super::*;
    use crate::asset::edit::joint_arrays::JointMovementEdit;

    fn geometry() -> ModelGeometry {
        let shift = VertexShift {
            position: Vec3::new(0.1, -2.5, 1.0e-7),
            weights: vec![(3, -0.25)],
            ..VertexShift::default()
        };
        let edit = SurfaceEdit {
            moved: [(70_000, shift.clone())].into(),
            removed: [4, 9].into(),
            added: vec![AddedVertex {
                sources: Vec::new(),
                shift,
            }],
            faces: vec![vec![0, 1, 2, 3]],
        };
        ModelGeometry {
            surfaces: [(12, edit.clone())].into(),
            added: vec![edit],
        }
    }

    fn track() -> TrackEdit {
        TrackEdit {
            removed: [2].into(),
            ..TrackEdit::default()
        }
    }

    fn joint_tracks() -> std::collections::BTreeMap<TrackPlace, TrackEdit> {
        let channel = JointChannel {
            kind: ChannelKind::Size,
            axis: 1,
        };
        [(TrackPlace { joint: 3, channel }, track())].into()
    }

    /// The file of some arrays that are written in an older way.
    fn file_of(version: u32, content: &impl serde::Serialize) -> Vec<u8> {
        let content = postcard::to_allocvec(content).expect("bytes");
        let mut file = MARK.to_vec();
        file.extend(version.to_le_bytes());
        file.extend(compress_to_vec_zlib(
            &content,
            CompressionLevel::DefaultLevel as u8,
        ));
        file
    }

    fn arrays() -> EditArrays {
        let movement = MovementOwner::Body(ClipKey { group: 1, index: 4 });
        let property = MaterialProperty::Layer {
            layer: 1,
            property: LayerProperty::Constant,
        };
        let place = MaterialTrackPlace {
            material: 9,
            channel: MaterialChannel { property, axis: 2 },
        };
        EditArrays {
            geometry: geometry(),
            pictures: [(3, TextureImage::new(1, 1, vec![9; 4]))].into(),
            added_pictures: vec![TextureImage::new(1, 2, vec![7; 8])],
            movements: [(
                movement,
                MovementEdit {
                    length: Some(12.5),
                    tracks: joint_tracks(),
                    materials_made_on: Some(Fingerprint(7)),
                    material_tracks: [(place, track())].into(),
                    ..MovementEdit::default()
                },
            )]
            .into(),
        }
    }

    #[test]
    fn arrays_are_read_as_they_are_written() {
        let file = write_arrays(&arrays()).expect("bytes");
        assert_eq!(read_arrays(&file).expect("the same"), arrays());
    }

    #[test]
    fn a_file_that_only_has_triangles_is_still_read() {
        let file = file_of(GEOMETRY_VERSION, &geometry());
        let expected = EditArrays {
            geometry: geometry(),
            ..EditArrays::default()
        };
        assert_eq!(read_arrays(&file).expect("the same"), expected);
    }

    #[test]
    fn a_file_whose_movements_only_change_joints_is_still_read() {
        let owner = MovementOwner::Part { part: 2, index: 0 };
        let movement = JointMovementEdit {
            name: Some("run".to_owned()),
            source: None,
            made_on: Some(Fingerprint(5)),
            is_removed: false,
            length: Some(3.0),
            left_paths: [1].into(),
            tracks: joint_tracks(),
        };
        let older = JointArrays {
            geometry: geometry(),
            pictures: std::collections::BTreeMap::new(),
            added_pictures: vec![TextureImage::new(1, 1, vec![3; 4])],
            movements: [(owner, movement)].into(),
        };
        let read = read_arrays(&file_of(JOINT_VERSION, &older)).expect("the same");
        assert_eq!((read.geometry, read.added_pictures.len()), (geometry(), 1));
        let expected = MovementEdit {
            name: Some("run".to_owned()),
            made_on: Some(Fingerprint(5)),
            length: Some(3.0),
            left_paths: [1].into(),
            tracks: joint_tracks(),
            ..MovementEdit::default()
        };
        assert_eq!(read.movements, [(owner, expected)].into());
    }

    #[test]
    fn another_file_is_refused() {
        let file = write_arrays(&arrays()).expect("bytes");
        assert!(matches!(read_arrays(b"PNG"), Err(ArrayFileError::Unknown)));
        let mut newer = file.clone();
        newer[MARK.len()] = 9;
        assert!(matches!(
            read_arrays(&newer),
            Err(ArrayFileError::Version { version: 9 })
        ));
        let cut = &file[..file.len() - 9];
        assert!(matches!(read_arrays(cut), Err(ArrayFileError::Compression(_))));
    }
}
