use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use capsule_model::edit::ModelEdit;

use super::EditFileError;
use super::array_file::{read_arrays, write_arrays};
use super::edit_arrays::EditArrays;
use super::edit_sheet::EditSheet;
use crate::asset::{AssetName, AssetReference, InvalidAssetName};
use crate::folder::ContentFolder;

/// Folder of the changes among the assets of a mod.
const FOLDER: &str = "model_edits";
/// End of the names of the files that tell the changes.
const SHEET_EXTENSION: &str = "toml";
/// End of the names of the files of the arrays.
const ARRAY_EXTENSION: &str = "bin";
/// End of the name of a file that is being written.
const UNFINISHED_EXTENSION: &str = "tmp";

/// Where a mod keeps what it changes of the model of a file, whatever its colours are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditFile {
    folder: ContentFolder,
    /// Name of its files without their extensions.
    stem: String,
}

impl EditFile {
    /// The place of the changes of a file, `assets` being the folder of the assets of the mod.
    #[must_use]
    pub fn of(assets: impl Into<ContentFolder>, asset: &AssetReference) -> Self {
        let file = asset.file.as_str();
        Self {
            folder: assets.into().join(FOLDER),
            stem: match asset.entry {
                Some(entry) => format!("{file}.{entry}"),
                None => file.to_owned(),
            },
        }
    }

    /// The file that tells the changes.
    #[must_use]
    pub fn sheet(&self) -> PathBuf {
        self.folder.path_of(&self.sheet_name())
    }

    /// Whether a file among the assets of a mod tells changes of a model, or holds what they need.
    pub(crate) fn is_change(path: &str) -> bool {
        changed(path).is_some()
    }

    /// Whether a file among the assets of a mod tells changes of an asset, or holds what they need.
    pub(crate) fn is_change_of(path: &str, asset: &str) -> bool {
        let end = changed(path).and_then(|name| name.strip_prefix(asset));
        end.is_some_and(|end| end.starts_with('.'))
    }

    /// Reads the changes, if there are any.
    ///
    /// # Errors
    /// Fails when a file cannot be read or is not valid.
    pub fn read(&self) -> Result<Option<ModelEdit>, EditFileError> {
        let text = match self.folder.read_text(&self.sheet_name()) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(source) => {
                return Err(EditFileError::Unreadable {
                    path: self.sheet(),
                    source,
                });
            }
        };
        let sheet: EditSheet = toml::from_str(&text).map_err(|source| EditFileError::Sheet {
            path: self.sheet(),
            source: Box::new(source),
        })?;
        let arrays = match &sheet.arrays {
            Some(name) => self.read_arrays(name)?,
            None => EditArrays::default(),
        };
        Ok(Some(sheet.edit(arrays)))
    }

    /// Writes the changes instead of those that were there, their files going away when nothing is changed.
    ///
    /// # Errors
    /// Fails when a file cannot be written, as those that are only in memory.
    pub fn write(&self, edit: &ModelEdit) -> Result<(), EditFileError> {
        let name = AssetName::try_from(format!("{}.{ARRAY_EXTENSION}", self.stem));
        let name = name.map_err(|InvalidAssetName { text }| EditFileError::Unwritable {
            path: text.into(),
            source: io::ErrorKind::InvalidFilename.into(),
        })?;
        let path = self.folder.path_of(name.as_str());
        if self.folder.on_disk().is_none() {
            return Err(EditFileError::Unwritable {
                path,
                source: io::ErrorKind::ReadOnlyFilesystem.into(),
            });
        }
        if edit.is_none() {
            remove(&self.sheet())?;
            return remove(&path);
        }
        let (mut sheet, arrays) = EditSheet::of(edit);
        let has_arrays = !arrays.is_empty();
        if has_arrays {
            replace(&path, &write_arrays(&arrays).map_err(EditFileError::Bytes)?)?;
        }
        sheet.arrays = has_arrays.then_some(name);
        replace(&self.sheet(), toml::to_string_pretty(&sheet)?.as_bytes())?;
        if has_arrays { Ok(()) } else { remove(&path) }
    }

    fn read_arrays(&self, name: &AssetName) -> Result<EditArrays, EditFileError> {
        let path = self.folder.path_of(name.as_str());
        let bytes = match self.folder.read(name.as_str()) {
            Ok(bytes) => bytes,
            Err(source) => return Err(EditFileError::Unreadable { path, source }),
        };
        read_arrays(&bytes).map_err(|source| EditFileError::Arrays { path, source })
    }

    fn sheet_name(&self) -> String {
        format!("{}.{SHEET_EXTENSION}", self.stem)
    }
}

/// What the file of some changes is named after, from its path among the assets of a mod.
fn changed(path: &str) -> Option<&str> {
    path.strip_prefix(FOLDER)?.strip_prefix('/')
}

/// Writes a file, the previous one staying whole until the new one is.
fn replace(path: &Path, content: &[u8]) -> Result<(), EditFileError> {
    let unwritable = |source| EditFileError::Unwritable {
        path: path.to_owned(),
        source,
    };
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(unwritable)?;
    }
    let unfinished = path.with_added_extension(UNFINISHED_EXTENSION);
    fs::write(&unfinished, content).map_err(unwritable)?;
    fs::rename(&unfinished, path).map_err(unwritable)
}

/// Takes a file away if it is there.
fn remove(path: &Path) -> Result<(), EditFileError> {
    match fs::remove_file(path) {
        Err(source) if source.kind() != io::ErrorKind::NotFound => Err(EditFileError::Unwritable {
            path: path.to_owned(),
            source,
        }),
        Ok(()) | Err(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::edit::{
        AddedJoint, AddedMaterial, AddedSurface, Fingerprint, ImageEdit, JointEdit, LayerEdit, LookEdit,
        MaterialEdit, ModelGeometry, MovementEdit, MovementOwner, PartEdit, SurfaceEdit, SurfaceLookEdit,
    };
    use capsule_model::material::{AlphaTest, BlendMode, Comparison, TextureLayer};
    use capsule_model::mesh::FaceCulling;
    use capsule_model::texture::{TextureImage, TextureWrap};
    use glam::{Affine2, Vec3};

    use super::*;

    fn edit() -> ModelEdit {
        ModelEdit {
            made_on: [(3, Fingerprint(0xab))].into(),
            surfaces: [(
                3,
                SurfaceLookEdit {
                    name: Some("Épaule".to_owned()),
                    is_removed: true,
                    ..SurfaceLookEdit::default()
                },
            )]
            .into(),
            added: vec![AddedSurface {
                name: None,
                part: 1,
                joint: 2,
                material: 0,
                culling: FaceCulling::Back,
            }],
            geometry: ModelGeometry {
                surfaces: [(
                    3,
                    SurfaceEdit {
                        removed: [7].into(),
                        ..SurfaceEdit::default()
                    },
                )]
                .into(),
                added: vec![SurfaceEdit::default()],
            },
            joints: [(
                1,
                PartEdit {
                    made_on: Some(Fingerprint(7)),
                    joints: [(
                        12,
                        JointEdit {
                            name: Some("Main".to_owned()),
                            turned: Vec3::new(0.1, 0.0, -1.0),
                            is_hidden: Some(false),
                            ..JointEdit::default()
                        },
                    )]
                    .into(),
                    added: vec![AddedJoint {
                        parent: 12,
                        ..AddedJoint::default()
                    }],
                },
            )]
            .into(),
            look: look(),
            movements: [(MovementOwner::Part { part: 0, index: 2 }, movement())].into(),
        }
    }

    /// Changes of everything a material and an image can be.
    fn look() -> LookEdit {
        let material = MaterialEdit {
            diffuse: Some(Vec3::new(0.2, 0.4, 1.0)),
            blend: Some(BlendMode::MultiplyAlpha),
            alpha_test: Some(AlphaTest {
                comparisons: [(Comparison::GreaterOrEqual, 128), (Comparison::Always, 0)],
                ..AlphaTest::default()
            }),
            follows_surfaces: true,
            removed_layers: [2].into(),
            layers: [(
                0,
                LayerEdit {
                    placement: Some(Affine2::from_angle(0.5)),
                    wrap: Some([TextureWrap::Clamp, TextureWrap::Mirror]),
                    ..LayerEdit::default()
                },
            )]
            .into(),
            added_layers: vec![TextureLayer::showing(5)],
            ..MaterialEdit::default()
        };
        let picture = |shade| Some(TextureImage::new(1, 1, vec![shade; 4]));
        LookEdit {
            materials: [(3, material.clone())].into(),
            added_materials: vec![AddedMaterial {
                source: Some(1),
                changes: material,
            }],
            images: [
                (
                    0,
                    ImageEdit {
                        name: Some("Œil".to_owned()),
                        picture: None,
                    },
                ),
                (
                    4,
                    ImageEdit {
                        name: None,
                        picture: picture(1),
                    },
                ),
            ]
            .into(),
            added_images: vec![ImageEdit {
                name: None,
                picture: picture(2),
            }],
        }
    }

    fn movement() -> MovementEdit {
        MovementEdit {
            name: Some("Salut".to_owned()),
            left_paths: [3].into(),
            ..MovementEdit::default()
        }
    }

    #[test]
    fn changes_are_read_as_they_are_written_and_go_away_with_the_last_one() {
        let root = std::env::temp_dir().join(format!("capsule_edit_file_{}", std::process::id()));
        let asset = AssetReference::inside("borg/pl00.pzz".to_owned().try_into().expect("a name"), 4);
        let file = EditFile::of(&root, &asset);
        assert_eq!(file.read().expect("nothing yet"), None);
        file.write(&edit()).expect("a folder that can be written");
        assert_eq!(file.read().expect("a valid file"), Some(edit()));
        let text = fs::read_to_string(file.sheet()).expect("a file");
        assert!(
            text.starts_with("arrays = \"borg/pl00.pzz.4.bin\"\n\n[made_on]\n3 = \"000000ab\"\n"),
            "{text}"
        );
        let only_look = ModelEdit {
            surfaces: edit().surfaces,
            ..ModelEdit::default()
        };
        file.write(&only_look).expect("a folder that can be written");
        assert_eq!(file.read().expect("a valid file"), Some(only_look));
        file.write(&ModelEdit::default()).expect("files that can go away");
        assert_eq!(file.read().expect("nothing any more"), None);
        let left = fs::read_dir(root.join(FOLDER).join("borg")).expect("a folder");
        assert_eq!(left.count(), 0);
        fs::remove_dir_all(&root).expect("a folder that can be removed");
    }

    #[test]
    fn changes_of_a_file_are_named_after_it() {
        let paths = [
            "model_edits/borg/pl00.pzz.4.toml",
            "model_edits/borg/pl00.pzz.bin",
            "model_edits/borg/pl00.pzzz.toml",
            "borg/pl00.pzz",
        ];
        assert_eq!(paths.map(EditFile::is_change), [true, true, true, false]);
        let is_of = |path: &str| EditFile::is_change_of(path, "borg/pl00.pzz");
        assert_eq!(paths.map(is_of), [true, true, false, false]);
    }

    #[test]
    fn a_file_that_is_not_valid_is_named() {
        let root = std::env::temp_dir().join(format!("capsule_wrong_edit_file_{}", std::process::id()));
        let asset = AssetReference::whole("title.arc".to_owned().try_into().expect("a name"));
        let file = EditFile::of(&root, &asset);
        fs::create_dir_all(root.join(FOLDER)).expect("a folder");
        fs::write(file.sheet(), "colour = 3").expect("a file");
        assert!(matches!(file.read(), Err(EditFileError::Sheet { .. })));
        fs::write(file.sheet(), "geometry = \"title.arc.bin\"").expect("a file");
        assert!(matches!(file.read(), Err(EditFileError::Unreadable { .. })));
        fs::remove_dir_all(&root).expect("a folder that can be removed");
    }
}
