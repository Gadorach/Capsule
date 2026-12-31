/// A code, written with its zeros and its ones, and what it stands for.
pub(in crate::video) type Code<T> = (&'static str, T);

/// Bits looked at first, then after them for the longer codes.
const STEP: u32 = 8;
const STEP_COUNT: usize = 1 << STEP;

/// What some bits lead to.
#[derive(Debug, Clone, Copy)]
enum Place<T> {
    /// No code starts so.
    Nothing,
    /// A code, whose length is known.
    Found { value: T, length: u32 },
    /// Codes that are longer, looked for from some position on.
    Further { start: usize },
}

/// Codes of different lengths, none of which starts another one.
#[derive(Debug)]
pub(in crate::video) struct CodeTable<T>(Vec<Place<T>>);

impl<T: Copy> CodeTable<T> {
    /// Number of bits of the longest code.
    pub(in crate::video) const LONGEST: u32 = 2 * STEP;

    /// Prepares some codes, those that are too long being unknown.
    pub(in crate::video) fn new(codes: &[Code<T>]) -> Self {
        let mut places = vec![Place::Nothing; STEP_COUNT];
        for (code, value) in codes {
            let mut start = 0;
            let mut code = *code;
            if let Some((first, rest)) = code.split_at_checked(STEP as usize)
                && !rest.is_empty()
            {
                let position = number(first);
                start = match places[position] {
                    Place::Further { start } => start,
                    Place::Nothing | Place::Found { .. } => {
                        let start = places.len();
                        places.resize(start + STEP_COUNT, Place::Nothing);
                        places[position] = Place::Further { start };
                        start
                    }
                };
                code = rest;
            }
            let length = code.len() as u32;
            let Some(free) = STEP.checked_sub(length) else {
                continue;
            };
            let first = start + (number(code) << free);
            for place in &mut places[first..first + (1 << free)] {
                *place = Place::Found {
                    value: *value,
                    length,
                };
            }
        }
        Self(places)
    }

    /// The code some bits start with, and its length.
    pub(in crate::video) fn find(&self, bits: u32) -> Option<(T, u32)> {
        let first = bits >> STEP;
        match self.0.get(first as usize)? {
            Place::Nothing => None,
            Place::Found { value, length } => Some((*value, *length)),
            Place::Further { start } => {
                let rest = bits as usize % STEP_COUNT;
                match self.0.get(start + rest)? {
                    Place::Found { value, length } => Some((*value, STEP + length)),
                    Place::Nothing | Place::Further { .. } => None,
                }
            }
        }
    }
}

/// The number some zeros and ones write.
fn number(bits: &str) -> usize {
    bits.bytes()
        .fold(0, |number, bit| number * 2 + usize::from(bit == b'1'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_found_whatever_follows_it() {
        let table = CodeTable::new(&[
            ("1", 'a'),
            ("01", 'b'),
            ("00000000011", 'c'),
            ("0000000001000001", 'd'),
        ]);
        assert_eq!(table.find(0b1000_0000_0000_0000), Some(('a', 1)));
        assert_eq!(table.find(0b1111_1111_1111_1111), Some(('a', 1)));
        assert_eq!(table.find(0b0110_0000_1000_0001), Some(('b', 2)));
        assert_eq!(table.find(0b0000_0000_0111_0110), Some(('c', 11)));
        assert_eq!(table.find(0b0000_0000_0100_0001), Some(('d', 16)));
        assert_eq!(table.find(0b0000_0000_0100_0000), None);
        assert_eq!(table.find(0b0010_0000_0000_0000), None);
    }
}
