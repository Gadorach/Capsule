use capsule_disc::bytes::{ByteView, OutOfBounds};
use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

const OFFSET_SIZE: usize = 2;
/// Closes a table.
const LAST_OFFSET: i16 = -1;

/// A table of offsets, each relative to the start of the table.
///
/// An offset can lead before its table, to data that several tables share.
#[derive(Debug, Clone, Copy)]
pub(super) struct OffsetTable<'a> {
    pub(super) data: ByteView<'a>,
    pub(super) start: usize,
}

impl<'a> OffsetTable<'a> {
    /// The table at an address.
    pub(super) fn open(executable: &'a DolExecutable, address: Address) -> Result<Self, DolExecutableError> {
        let (data, start) = executable.section(address)?;
        Ok(Self { data, start })
    }

    /// Number of entries: a table ends with a mark, or where the data of its entries starts.
    pub(super) fn count(&self) -> Result<usize, OutOfBounds> {
        let mut count = 0;
        let mut end = usize::MAX;
        while count * OFFSET_SIZE < end {
            let offset = self.offset(count)?;
            if offset == LAST_OFFSET {
                break;
            }
            if let Ok(offset) = usize::try_from(offset) {
                end = end.min(offset);
            }
            count += 1;
        }
        Ok(count)
    }

    /// What an entry leads to.
    pub(super) fn entry(&self, index: usize) -> Result<Self, OutOfBounds> {
        let offset = self.offset(index)?;
        let start = self.start.checked_add_signed(offset.into()).ok_or(OutOfBounds {
            offset: self.start,
            length: OFFSET_SIZE,
            available: self.data.len(),
        })?;
        Ok(Self { start, ..*self })
    }

    fn offset(&self, index: usize) -> Result<i16, OutOfBounds> {
        self.data.i16(self.start + index * OFFSET_SIZE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(data: &[u8], start: usize) -> OffsetTable<'_> {
        OffsetTable {
            data: ByteView::new(data),
            start,
        }
    }

    #[test]
    fn a_table_ends_with_a_mark() {
        assert_eq!(table(&[0, 9, 0, 9, 0xff, 0xff], 0).count(), Ok(2));
    }

    #[test]
    fn a_table_ends_where_its_data_starts() {
        assert_eq!(table(&[0, 4, 0, 6, 0, 1, 0, 1], 0).count(), Ok(2));
    }

    #[test]
    fn an_entry_can_lead_before_its_table() {
        let data = [7, 7, 0, 4, 0xff, 0xfe, 0, 0];
        let table = table(&data, 2);
        assert_eq!(table.count(), Ok(2));
        assert_eq!(table.entry(0).map(|entry| entry.start), Ok(6));
        assert_eq!(table.entry(1).map(|entry| entry.start), Ok(0));
    }
}
