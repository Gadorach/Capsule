use capsule_disc::bytes::OutOfBounds;
use image::ImageError;
use thiserror::Error;

use crate::edit::ModelEditError;
#[cfg(not(target_os = "vita"))]
use crate::enlargement::NetworkError;
use crate::source::NeighbourError;

/// Why a model, an animation or a collision mesh could not be decoded.
#[derive(Debug, Error)]
pub enum DecodeError {
    /// An offset points outside the file.
    #[error("the file refers to data outside itself")]
    OutOfBounds(#[from] OutOfBounds),
    /// The file has no scene to display.
    #[error("the file has no scene")]
    MissingScene,
    /// A structure lacks a part it cannot do without.
    #[error("the {structure} at {offset:#x} has no {field}")]
    MissingField {
        /// Kind of structure.
        structure: &'static str,
        /// Position of the structure.
        offset: usize,
        /// Part that is missing.
        field: &'static str,
    },
    /// A texture uses a format the console does not have.
    #[error("texture format {format:#x} is unknown")]
    UnknownTextureFormat {
        /// Format number.
        format: u32,
    },
    /// The colours of a texture are changed with a value that does not come from the texture.
    #[error("colour input {input:#x} of a texture is not supported")]
    UnsupportedColourInput {
        /// Input number.
        input: u8,
    },
    /// The colours of a texture are changed with a comparison.
    #[error("colour operation {operation:#x} of a texture is not supported")]
    UnsupportedColourOperation {
        /// Operation number.
        operation: u8,
    },
    /// A display list contains an instruction the console does not have.
    #[error("drawing instruction {instruction:#x} at {offset:#x} is unknown")]
    UnknownInstruction {
        /// Instruction number.
        instruction: u8,
        /// Position of the instruction.
        offset: usize,
    },
    /// The file is of no format that has models.
    #[error("the file is damaged, or is not an ARC, FBX or glTF file")]
    UnknownFormat(#[source] OutOfBounds),
    /// The file is not a valid glTF one.
    #[error("the glTF file is not valid")]
    Gltf(#[from] gltf::Error),
    /// The file is not a valid FBX one.
    #[error("the FBX file is not valid: {reason}")]
    Fbx {
        /// What is wrong with it.
        reason: String,
    },
    /// A part of the data of a glTF file is not in it.
    #[error("the view {view} of the glTF file goes beyond its buffer")]
    MissingData {
        /// Number of the view.
        view: usize,
    },
    /// An animation of a glTF file moves what is not in it, or moves it in an unknown way.
    #[error("the animation {animation} of the glTF file moves something unknown")]
    UnknownTarget {
        /// Number of the animation.
        animation: usize,
    },
    /// Numbers of a glTF file are not those that their use asks for.
    #[error(
        "the accessor {accessor} of the glTF file is missing, goes beyond its view, or has not the type its use needs"
    )]
    WrongNumbers {
        /// Number of the accessor.
        accessor: usize,
    },
    /// A picture inside a glTF file has no format.
    #[error("a picture inside the glTF file has no `mimeType`")]
    UnknownPictureFormat,
    /// A surface has triangles whose corners are not in the file.
    #[error("a surface of the file refers to corners it does not have")]
    MissingCorner,
    /// A file that another one needs cannot be read.
    #[error("cannot read `{name}`, which the file names")]
    Neighbour {
        /// Name of the missing file, as the other one gives it.
        name: String,
        /// The failure.
        #[source]
        source: NeighbourError,
    },
    /// A file needs another one without giving its name.
    #[error("the file needs a picture and does not name it")]
    UnnamedNeighbour,
    /// The file is a picture that is damaged or of an unknown format.
    #[error("the picture cannot be read")]
    Picture(#[source] ImageError),
    /// A picture of the file is damaged or of an unknown format.
    #[error("the picture `{name}` cannot be read")]
    NamedPicture {
        /// Name of the picture.
        name: String,
        /// The failure.
        #[source]
        source: ImageError,
    },
    /// Nothing in the file can be collided with.
    #[error("the file has no surface to collide with")]
    MissingSurface,
    /// The file is not a collision mesh.
    #[error("the file is not a collision mesh")]
    NotACollisionMesh,
    /// The file does not hold pictures.
    #[error("the file does not hold pictures")]
    NotAPictureFile,
    /// The letters of a file of texts are too few or its picture is missing.
    #[error("the file of texts has no letters")]
    MissingLetters,
    /// The file is not a network that makes pictures larger.
    #[error("the network that makes pictures larger cannot be read")]
    #[cfg(not(target_os = "vita"))]
    Network(#[from] NetworkError),
    /// What has been changed in the model was made on another one.
    #[error("the changes of the model do not fit it")]
    Edit {
        /// Position of the changes among those of the file.
        position: usize,
        /// The failure.
        #[source]
        source: ModelEditError,
    },
}
