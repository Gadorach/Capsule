//! A whole model.

mod decode;
mod repaintable;
mod whole_model;

pub(crate) use decode::{ModelDecoder, SCENE_SYMBOL};
pub use repaintable::Repaintable;
pub use whole_model::Model;
