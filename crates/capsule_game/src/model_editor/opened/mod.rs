//! The model that is open, and what the player sees of it.

mod clip_reader;
mod model_look;
mod notice;
mod opened_model;
mod shown_surfaces;
mod texture_shelf;

pub use clip_reader::read_clips;
pub use notice::Notice;
pub use opened_model::OpenedModel;
pub use shown_surfaces::ShownSurfaces;
pub use texture_shelf::TextureShelf;
