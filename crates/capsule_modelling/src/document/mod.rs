//! A model being edited.
//!
//! The position of a joint, a surface, a material or an image never changes: what is taken away stays as a mark, and
//! what is added comes last, so that everything that names them by their position still finds them.

mod changes;
mod document_joint;
mod document_material;
mod document_movement;
mod document_part;
mod document_surface;
mod document_texture;
mod material_work;
mod model_assembly;
mod model_document;
mod model_pose;
mod named_clip;
mod pose_moment;
#[cfg(test)]
pub(crate) mod testing;

pub use document_joint::DocumentJoint;
pub use document_material::DocumentMaterial;
pub use document_movement::DocumentMovement;
pub use document_part::DocumentPart;
pub use document_surface::DocumentSurface;
pub use document_texture::DocumentTexture;
pub use model_assembly::ModelAssembly;
pub use model_document::ModelDocument;
pub use model_pose::ModelPose;
pub use named_clip::NamedClip;
pub use pose_moment::PoseMoment;
