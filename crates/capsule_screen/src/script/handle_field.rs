use capsule_script::engine::DescribedFunctions as _;
use rhai::{Dynamic, Engine};

use super::failure::mismatch;
use crate::board::Shared;

/// Changes a field, or gives the type it expects.
pub(super) type FieldWriter<T> = fn(&mut T, &Dynamic) -> Result<(), &'static str>;

/// A field the scripts read and change on something the screen shows.
pub(super) struct HandleField<T: 'static> {
    pub(super) name: &'static str,
    /// What it holds.
    pub(super) comment: &'static str,
    pub(super) read: fn(&T) -> Dynamic,
    /// Nothing when the scripts cannot change it.
    pub(super) write: Option<FieldWriter<T>>,
}

/// Lets the scripts use some fields of what a handle holds.
pub(super) fn register_fields<Handle, T>(
    engine: &mut Engine,
    fields: &'static [HandleField<T>],
    held: fn(&Handle) -> &Shared<T>,
) where
    Handle: Clone + Send + Sync + 'static,
    T: Send + 'static,
{
    for field in fields {
        engine.describe_get(field.name, field.comment, move |handle: &mut Handle| {
            (field.read)(&held(handle).lock())
        });
        if let Some(write) = field.write {
            engine.describe_set(
                field.name,
                field.comment,
                move |handle: &mut Handle, value: Dynamic| {
                    write(&mut held(handle).lock(), &value)
                        .map_err(|expected| mismatch(expected, value.type_name()))
                },
            );
        }
    }
}
