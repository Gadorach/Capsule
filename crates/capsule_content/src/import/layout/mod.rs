//! Projectiles and parts of the borgs whose records are described by the content instead of the program.

mod carried;
mod carried_reader;
mod draft;
mod field_meaning;
mod layout_error;
mod layout_field;
mod layout_reader;
mod layout_reference;
mod layout_table;
mod other_projectile;
mod particular_constants;
mod record_layout;
mod shot_record;

pub(super) use carried_reader::CarriedReader;
pub use field_meaning::FieldMeaning;
pub use layout_error::LayoutError;
pub use layout_field::LayoutField;
pub(super) use layout_reader::{LayoutReader, LayoutRequest};
pub use layout_reference::LayoutReference;
pub use layout_table::{LayoutTable, RecordIndex};
pub use other_projectile::OtherProjectile;
pub use particular_constants::ParticularConstants;
pub use record_layout::RecordLayout;
pub use shot_record::ShotRecord;
