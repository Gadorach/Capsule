//! Definitions as tables, and how layers complete each other.

mod compose;
mod definition_key;
mod difference;
mod layer_error;
mod layer_stack;
mod layer_tables;
mod merge;
mod merged_definition;
mod typed_table;

pub use compose::compose;
pub use definition_key::DefinitionKey;
pub use difference::difference;
pub use layer_error::LayerError;
pub use layer_stack::{BASE_FIELD, LayerStack};
pub use layer_tables::{Layer, SCRIPT_FIELD};
pub use merge::{merge, removal};
pub use merged_definition::MergedDefinition;
pub use typed_table::{FieldError, typed_table, typed_text};
