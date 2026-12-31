//! The models the player can open.

mod catalogue_choice;
mod catalogue_outcome;
mod catalogue_panel;
mod clip_uses;
mod model_catalogue;
mod model_entry;
mod model_figure;
mod model_kind;
mod model_variant;

pub use catalogue_choice::CatalogueChoice;
pub use catalogue_outcome::CatalogueOutcome;
pub use catalogue_panel::{CatalogueContent, CataloguePanel};
pub use clip_uses::ClipUses;
pub use model_catalogue::ModelCatalogue;
pub use model_entry::ModelEntry;
pub use model_figure::ModelFigure;
pub use model_kind::ModelKind;
pub use model_variant::ModelVariant;
