use sha2::{Digest, Sha256};

use super::{Address, DolExecutableError};
use crate::bytes::{ByteView, OutOfBounds};
use crate::image::DiscImage;

const HEADER_SIZE: usize = 0x100;
const SECTION_COUNT: usize = 18;
const SECTION_OFFSETS: usize = 0x00;
const SECTION_ADDRESSES: usize = 0x48;
const SECTION_SIZES: usize = 0x90;
const WORD_SIZE: usize = 4;

#[derive(Debug, Clone)]
struct Section {
    address: u32,
    data: Vec<u8>,
}

/// The sections of the executable, addressed the way the game addresses them.
#[derive(Debug, Clone)]
pub struct DolExecutable {
    sections: Vec<Section>,
}

impl DolExecutable {
    /// An executable made of sections, each one with the address of its first byte.
    pub fn new(sections: impl IntoIterator<Item = (Address, Vec<u8>)>) -> Self {
        let sections = sections.into_iter();
        Self {
            sections: sections
                .map(|(address, data)| Section {
                    address: address.0,
                    data,
                })
                .collect(),
        }
    }

    /// Reads the executable from the disc.
    ///
    /// # Errors
    /// Fails when the image cannot be read or the header is damaged.
    pub fn open(image: &DiscImage) -> Result<Self, DolExecutableError> {
        Self::open_checked(image, None)
    }

    /// Optionally verify the SHA-256 of the header followed by the nonempty
    /// sections in header order, without reading the executable a second time.
    ///
    /// # Errors
    /// Fails on a read error, a damaged header or an unexpected executable.
    pub fn open_checked(image: &DiscImage, sha256: Option<&str>) -> Result<Self, DolExecutableError> {
        let start = image.executable_offset();
        let header_bytes = image.read(start, HEADER_SIZE as u64)?;
        let mut digest = sha256.map(|_| Sha256::new_with_prefix(&header_bytes));
        let header = ByteView::new(&header_bytes);
        let field = |table: usize, index: usize| {
            header
                .u32(table + index * WORD_SIZE)
                .map_err(DolExecutableError::DamagedHeader)
        };
        let mut sections = Vec::new();
        for index in 0..SECTION_COUNT {
            let size = field(SECTION_SIZES, index)?;
            if size == 0 {
                continue;
            }
            let offset = u64::from(field(SECTION_OFFSETS, index)?);
            let data = image.read(start + offset, u64::from(size))?;
            if let Some(hash) = &mut digest {
                hash.update(&data);
            }
            sections.push((Address(field(SECTION_ADDRESSES, index)?), data));
        }
        if let (Some(hash), Some(expected)) = (digest, sha256) {
            use std::fmt::Write;

            let mut actual = String::with_capacity(64);
            for byte in hash.finalize() {
                write!(actual, "{byte:02x}").expect("writing to a string");
            }
            if actual != expected {
                return Err(DolExecutableError::UnexpectedExecutable);
            }
        }
        Ok(Self::new(sections))
    }

    /// Returns everything from `address` to the end of its section.
    ///
    /// # Errors
    /// Fails when no section covers the address.
    pub fn tail(&self, address: Address) -> Result<ByteView<'_>, DolExecutableError> {
        let (section, position) = self.section(address)?;
        section
            .tail(position)
            .map_err(|_| DolExecutableError::Unmapped { address, length: 1 })
    }

    /// Returns the whole section that covers `address`, and the position of the address in it.
    ///
    /// # Errors
    /// Fails when no section covers the address.
    pub fn section(&self, address: Address) -> Result<(ByteView<'_>, usize), DolExecutableError> {
        self.sections
            .iter()
            .find_map(|section| {
                let position = address.0.checked_sub(section.address)? as usize;
                (position < section.data.len()).then(|| (ByteView::new(&section.data), position))
            })
            .ok_or(DolExecutableError::Unmapped { address, length: 1 })
    }

    /// Returns `length` bytes at `address`.
    ///
    /// # Errors
    /// Fails when no section covers the whole range.
    pub fn slice(&self, address: Address, length: usize) -> Result<ByteView<'_>, DolExecutableError> {
        self.tail(address)?
            .slice(0, length)
            .map(ByteView::new)
            .map_err(|_| DolExecutableError::Unmapped { address, length })
    }

    fn value<T>(
        &self,
        address: Address,
        read: impl FnOnce(ByteView) -> Result<T, OutOfBounds>,
    ) -> Result<T, DolExecutableError> {
        read(self.tail(address)?).map_err(|_| DolExecutableError::Unmapped {
            address,
            length: size_of::<T>(),
        })
    }

    /// Reads a signed byte.
    ///
    /// # Errors
    /// Fails when no section covers the address.
    pub fn i8(&self, address: Address) -> Result<i8, DolExecutableError> {
        self.value(address, |view| view.i8(0))
    }

    /// Reads an unsigned byte.
    ///
    /// # Errors
    /// Fails when no section covers the address.
    pub fn u8(&self, address: Address) -> Result<u8, DolExecutableError> {
        self.value(address, |view| view.u8(0))
    }

    /// Reads a signed halfword.
    ///
    /// # Errors
    /// Fails when no section covers the address.
    pub fn i16(&self, address: Address) -> Result<i16, DolExecutableError> {
        self.value(address, |view| view.i16(0))
    }

    /// Reads an unsigned word.
    ///
    /// # Errors
    /// Fails when no section covers the address.
    pub fn u32(&self, address: Address) -> Result<u32, DolExecutableError> {
        self.value(address, |view| view.u32(0))
    }

    /// Reads three numbers.
    ///
    /// # Errors
    /// Fails when no section covers the address.
    pub fn vector3(&self, address: Address) -> Result<[f32; 3], DolExecutableError> {
        self.value(address, |view| view.vector3(0))
    }

    /// Reads a text up to its zero byte, which is left out.
    ///
    /// # Errors
    /// Fails when no section covers the address or the text never ends.
    pub fn text(&self, address: Address) -> Result<&[u8], DolExecutableError> {
        self.tail(address)?
            .terminated(0)
            .map_err(|_| DolExecutableError::Unmapped { address, length: 1 })
    }

    /// Reads an unsigned halfword.
    ///
    /// # Errors
    /// Fails when no section covers the address.
    pub fn u16(&self, address: Address) -> Result<u16, DolExecutableError> {
        self.value(address, |view| view.u16(0))
    }

    /// Reads a single-precision float.
    ///
    /// # Errors
    /// Fails when no section covers the address.
    pub fn f32(&self, address: Address) -> Result<f32, DolExecutableError> {
        self.value(address, |view| view.f32(0))
    }

    /// Reads the pointer at `address`, which is `None` when it leads nowhere.
    ///
    /// # Errors
    /// Fails when no section covers the address.
    pub fn pointer(&self, address: Address) -> Result<Option<Address>, DolExecutableError> {
        let target = Address(self.value(address, |view| view.u32(0))?);
        Ok(self.tail(target).is_ok().then_some(target))
    }

    /// Reads entry `index` of the pointer table at `table`.
    ///
    /// # Errors
    /// Fails when no section covers the entry.
    pub fn table_pointer(&self, table: Address, index: u32) -> Result<Option<Address>, DolExecutableError> {
        self.pointer(table.offset(index * WORD_SIZE as u32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn executable() -> DolExecutable {
        let data = [0x8000_1004_u32, 0x3f80_0000, 0]
            .iter()
            .flat_map(|word| word.to_be_bytes())
            .collect();
        DolExecutable::new([(Address(0x8000_1000), data)])
    }

    #[test]
    fn values_are_read_by_address() {
        let executable = executable();
        assert_eq!(executable.f32(Address(0x8000_1004)).expect("mapped"), 1.0);
        assert_eq!(
            executable.pointer(Address(0x8000_1000)).expect("mapped"),
            Some(Address(0x8000_1004))
        );
        assert_eq!(
            executable.table_pointer(Address(0x8000_1000), 2).expect("mapped"),
            None
        );
    }

    #[test]
    fn a_section_gives_what_is_before_an_address() {
        let executable = executable();
        let (section, position) = executable.section(Address(0x8000_1004)).expect("mapped");
        assert_eq!((section.len(), position), (12, 4));
    }

    #[test]
    fn unmapped_addresses_are_errors() {
        let executable = executable();
        assert!(executable.slice(Address(0x8000_1008), 8).is_err());
        assert!(executable.tail(Address(0x8000_100c)).is_err());
        assert!(executable.tail(Address(0x7fff_ffff)).is_err());
    }
}
