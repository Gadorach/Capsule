/// Name of the addition of the maker of the films of the disc.
const NAME: &[u8] = b"IDCPREC\0";
/// Characters of the size of its value, which comes before the value itself.
const LENGTH_SIZE: usize = 8;
const VALUE_SIZE: usize = 8;
const ZERO: u8 = b'0';

/// How finely the average level of a block is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::video) struct LevelPrecision {
    /// Bits of a level.
    bits: u32,
}

impl LevelPrecision {
    const STANDARD: Self = Self { bits: 8 };
    const FINE: Self = Self { bits: 11 };

    /// The precision the free part of a stream asks for, if it does.
    pub(in crate::video) fn find(content: &[u8]) -> Option<Self> {
        let start = content.windows(NAME.len()).position(|bytes| bytes == NAME)?;
        let value = content
            .get(start + NAME.len() + LENGTH_SIZE..)?
            .get(..VALUE_SIZE)?;
        let is_fine = value.iter().any(|digit| *digit != ZERO);
        Some(if is_fine { Self::FINE } else { Self::STANDARD })
    }

    /// The level that the first block of a slice changes from.
    pub(in crate::video) const fn middle(self) -> i32 {
        1 << (self.bits - 1)
    }

    /// What a level is multiplied by to be a coefficient.
    pub(in crate::video) const fn step(self) -> i32 {
        1 << (Self::FINE.bits - self.bits)
    }
}

impl Default for LevelPrecision {
    fn default() -> Self {
        Self::STANDARD
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_free_part_of_the_stream_tells_the_precision() {
        let find = |text: &str| LevelPrecision::find(text.as_bytes());
        let fine = find("..START\x0000000028IDCPREC\x000000000800000003END\x0000000000");
        assert_eq!(fine.map(|fine| (fine.middle(), fine.step())), Some((1024, 1)));
        let usual = find("IDCPREC\x000000000800000000");
        assert_eq!(usual.map(|usual| (usual.middle(), usual.step())), Some((128, 8)));
        assert_eq!(usual, Some(LevelPrecision::default()));
        assert_eq!(find("IDCPREC\x0000000008000"), None);
        assert_eq!(find("<SUDPS_><000004>"), None);
    }
}
