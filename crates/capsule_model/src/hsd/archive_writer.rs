use super::PublicSymbol;
use super::archive::{
    DATA_SIZE_FIELD, HEADER_SIZE, POINTER_SIZE, PUBLIC_COUNT_FIELD, RELOCATION_COUNT_FIELD,
};

/// Position in the header of the size of the whole file.
const FILE_SIZE_FIELD: usize = 0x00;
/// The console reads images, numbers and drawing instructions from such boundaries.
const BLOCK_SIZE: usize = 0x20;

/// The structures of an archive that is being written.
#[derive(Debug, Clone, Default)]
pub(crate) struct ArchiveWriter {
    data: Vec<u8>,
    /// Where the pointers are.
    pointers: Vec<usize>,
}

impl ArchiveWriter {
    /// Adds a structure whose numbers are zero until they are set, and tells where it is.
    pub(crate) fn structure(&mut self, size: usize) -> usize {
        self.start_at_a_multiple_of(POINTER_SIZE);
        let start = self.data.len();
        self.data.resize(start + size, 0);
        start
    }

    /// Adds what the console reads by blocks, and tells where it is.
    pub(crate) fn blocks(&mut self, content: &[u8]) -> usize {
        self.start_at_a_multiple_of(BLOCK_SIZE);
        let start = self.data.len();
        self.data.extend(content);
        self.start_at_a_multiple_of(BLOCK_SIZE);
        start
    }

    /// Adds a list of pointers that ends with none, and tells where it is.
    pub(crate) fn list(&mut self, targets: &[usize]) -> usize {
        let list = self.structure((targets.len() + 1) * POINTER_SIZE);
        for (position, target) in targets.iter().enumerate() {
            self.point(list + position * POINTER_SIZE, *target);
        }
        list
    }

    /// Adds structures of a same kind, each one leading to the next one by its field `next`.
    ///
    /// Tells where the first one is.
    pub(crate) fn chain(&mut self, structures: &[usize], next: usize) -> Option<usize> {
        for pair in structures.windows(2) {
            if let [structure, following] = pair {
                self.point(structure + next, *following);
            }
        }
        structures.first().copied()
    }

    /// Writes some bytes in a structure.
    pub(crate) fn set<const LENGTH: usize>(&mut self, place: usize, bytes: [u8; LENGTH]) {
        if let Some(target) = self.data.get_mut(place..place + LENGTH) {
            target.copy_from_slice(&bytes);
        }
    }

    /// Writes numbers in a row in a structure.
    pub(crate) fn set_numbers(&mut self, place: usize, numbers: &[f32]) {
        for (position, number) in numbers.iter().enumerate() {
            self.set(place + position * size_of::<f32>(), number.to_be_bytes());
        }
    }

    /// Makes a field lead to a structure.
    pub(crate) fn point(&mut self, field: usize, target: usize) {
        self.set(field, word(target).to_be_bytes());
        self.pointers.push(field);
    }

    /// Makes a field lead to a structure, if there is one.
    pub(crate) fn point_to_any(&mut self, field: usize, target: Option<usize>) {
        if let Some(target) = target {
            self.point(field, target);
        }
    }

    /// The whole file, or nothing when it is too large for its format.
    pub(crate) fn finish(mut self, symbols: &[PublicSymbol]) -> Option<Vec<u8>> {
        self.start_at_a_multiple_of(BLOCK_SIZE);
        self.pointers.sort_unstable();
        let (mut publics, mut names) = (Vec::new(), Vec::new());
        for symbol in symbols {
            publics.extend(word(symbol.offset).to_be_bytes());
            publics.extend(word(names.len()).to_be_bytes());
            names.extend(symbol.name.as_bytes());
            names.push(0);
        }
        let mut file = vec![0; HEADER_SIZE];
        file.extend(&self.data);
        file.extend(
            self.pointers
                .iter()
                .flat_map(|pointer| word(*pointer).to_be_bytes()),
        );
        file.extend(publics);
        file.extend(names);
        let size = u32::try_from(file.len()).ok()?;
        let counts = [
            (FILE_SIZE_FIELD, size),
            (DATA_SIZE_FIELD, word(self.data.len())),
            (RELOCATION_COUNT_FIELD, word(self.pointers.len())),
            (PUBLIC_COUNT_FIELD, word(symbols.len())),
        ];
        for (field, count) in counts {
            file[field..field + size_of::<u32>()].copy_from_slice(&count.to_be_bytes());
        }
        Some(file)
    }

    fn start_at_a_multiple_of(&mut self, size: usize) {
        self.data.resize(self.data.len().next_multiple_of(size), 0);
    }
}

/// A place as the file has it, a file that is too large being refused once it is whole.
fn word(place: usize) -> u32 {
    u32::try_from(place).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hsd::Archive;

    #[test]
    fn what_is_written_is_read_again() {
        let mut writer = ArchiveWriter::default();
        let numbers = writer.structure(8);
        writer.set_numbers(numbers, &[1.5, -2.0]);
        let pixels = writer.blocks(&[7]);
        assert_eq!(pixels, BLOCK_SIZE);
        let first = writer.structure(8);
        let second = writer.structure(8);
        assert_eq!(writer.chain(&[first, second], 4), Some(first));
        assert_eq!(writer.chain(&[], 4), None);
        writer.point_to_any(first, Some(pixels));
        writer.point_to_any(second, None);
        let list = writer.list(&[numbers, first]);
        let symbol = PublicSymbol {
            name: "scene_data".to_owned(),
            offset: list,
        };
        let file = writer
            .finish(std::slice::from_ref(&symbol))
            .expect("a small file");
        let archive = Archive::parse(&file).expect("a valid file");
        assert_eq!(archive.symbols(), [symbol]);
        assert_eq!(archive.pointer_array(list).collect::<Vec<_>>(), [numbers, first]);
        assert_eq!(archive.data().f32(numbers + 4), Ok(-2.0));
        assert_eq!(archive.pointer(first + 4), Some(second));
        assert_eq!(archive.pointer(second), None);
        assert_eq!(archive.data().u8(pixels), Ok(7));
        assert!(archive.wrapper().is_empty());
    }
}
