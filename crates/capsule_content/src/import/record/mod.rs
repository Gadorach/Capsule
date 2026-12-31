//! Reads tables of records as the bindings describe them.

mod field_kind;
mod record_binding;
mod table_binding;
mod table_reader;

pub use field_kind::FieldKind;
pub(super) use record_binding::bits;
pub use record_binding::{FieldBinding, RecordBinding};
pub use table_binding::TableBinding;
pub(super) use table_reader::TableReader;
