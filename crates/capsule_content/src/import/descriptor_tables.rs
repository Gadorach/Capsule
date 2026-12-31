use capsule_disc::bytes::{ByteView, OutOfBounds};

use super::offset_table::OffsetTable;

/// Marks a group of the shared table.
const SHARED_GROUP: u8 = 0x80;
/// Group of the movements, whichever of its own the borg has for them.
const MOVEMENT_GROUP: u8 = 0;

/// The two tables that say which clip a script starts.
#[derive(Debug, Clone, Copy)]
pub(super) struct DescriptorTables<'a> {
    /// The table of the borg.
    pub(super) own: OffsetTable<'a>,
    /// The table most borgs have in common, which their reactions use.
    pub(super) shared: OffsetTable<'a>,
    /// Group of its own that the borg takes its movements from.
    pub(super) movements: u8,
}

impl<'a> DescriptorTables<'a> {
    /// The data that starts with a descriptor.
    pub(super) fn descriptor(&self, group: u8, variant: u8) -> Result<ByteView<'a>, OutOfBounds> {
        let table = if group & SHARED_GROUP == 0 {
            self.own
        } else {
            self.shared
        };
        let group = if group == MOVEMENT_GROUP {
            self.movements
        } else {
            group & !SHARED_GROUP
        };
        let descriptor = table.entry(group.into())?.entry(variant.into())?;
        table.data.tail(descriptor.start)
    }
}
