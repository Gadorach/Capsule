const PREFIX: [u8; 3] = [0, 0, 1];
/// Size of the prefix with the code that follows it.
const MARK_SIZE: usize = PREFIX.len() + 1;

/// A part of a stream, from its mark to the next one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Section {
    /// What the part is.
    pub(super) code: u8,
    bytes: Vec<u8>,
}

impl Section {
    /// What comes after the mark.
    pub(super) fn content(&self) -> &[u8] {
        &self.bytes[MARK_SIZE..]
    }
}

/// Cuts a stream that comes little by little into sections.
#[derive(Debug, Default)]
pub(super) struct SectionReader {
    /// The section that is not whole yet, or what comes before the first one.
    bytes: Vec<u8>,
    is_inside: bool,
    /// Bytes in which no prefix starts.
    searched: usize,
    is_finished: bool,
}

impl SectionReader {
    pub(super) fn push(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    /// Tells that nothing more comes, which makes the last section whole.
    pub(super) const fn finish(&mut self) {
        self.is_finished = true;
    }

    pub(super) const fn is_finished(&self) -> bool {
        self.is_finished
    }

    /// The next section, unless its end is not there yet.
    pub(super) fn next_section(&mut self) -> Option<Section> {
        loop {
            let start = self.searched.max(if self.is_inside { MARK_SIZE } else { 0 });
            let rest = self.bytes.get(start..).unwrap_or_default();
            let found = rest.windows(PREFIX.len()).position(|bytes| bytes == PREFIX);
            let next = match found {
                Some(position) => self.bytes.split_off(start + position),
                None if self.is_finished && self.is_inside => Vec::new(),
                None => {
                    self.searched = start.max(self.bytes.len().saturating_sub(PREFIX.len() - 1));
                    return None;
                }
            };
            let bytes = std::mem::replace(&mut self.bytes, next);
            self.searched = 0;
            let was_inside = std::mem::replace(&mut self.is_inside, found.is_some());
            if was_inside && let Some(code) = bytes.get(PREFIX.len()) {
                return Some(Section { code: *code, bytes });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sections_are_the_same_whatever_the_parts() {
        let stream = [9, 9, 0, 0, 1, 0xb3, 5, 0, 0, 0, 1, 0, 7, 8, 0, 0, 1, 0xb7];
        for size in 1..=stream.len() {
            let mut reader = SectionReader::default();
            let mut sections = Vec::new();
            for part in stream.chunks(size) {
                reader.push(part);
                sections.extend(std::iter::from_fn(|| reader.next_section()));
            }
            assert_eq!(sections.len(), 2, "{size}");
            reader.finish();
            sections.extend(std::iter::from_fn(|| reader.next_section()));
            let known: Vec<_> = sections
                .iter()
                .map(|section| (section.code, section.content()))
                .collect();
            let expected: [(u8, &[u8]); 3] = [(0xb3, &[5, 0]), (0, &[7, 8]), (0xb7, &[])];
            assert_eq!(known, expected, "{size}");
        }
    }
}
