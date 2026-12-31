//! Where the changes of a model go, and what is asked before they are lost.

mod departure;
mod model_file;

pub use departure::Departure;
pub use model_file::{ModelFile, ModelOwner};
