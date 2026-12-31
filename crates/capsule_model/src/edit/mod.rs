//! Changes made to a model, kept as differences from its file so that they hold nothing of it.

mod fields;
mod fingerprint;
mod material;
mod model_edit;
mod model_edit_error;
mod model_geometry;
mod movement;
mod skeleton;
mod surface;

pub use fingerprint::{Fingerprint, InvalidFingerprint};
pub use material::{AddedMaterial, ImageEdit, LayerEdit, LookEdit, MaterialEdit};
pub use model_edit::ModelEdit;
pub use model_edit_error::ModelEditError;
pub use model_geometry::ModelGeometry;
pub use movement::{
    KeyShift, MaterialTrackPlace, MovementEdit, MovementOwner, TrackEdit, TrackEditError, TrackPlace,
};
pub use skeleton::{AddedJoint, FIRST_ADDED_SLOT, JointEdit, PartEdit};
pub use surface::{
    AddedSurface, AddedVertex, SourceVertex, SurfaceEdit, SurfaceEditError, SurfaceLookEdit, SurfaceSource,
    VertexShift,
};
