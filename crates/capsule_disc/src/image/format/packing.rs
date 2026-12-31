use super::junk_generator::{JunkGenerator, SEED_LENGTH};
use crate::bytes::{ByteView, OutOfBounds};

const WORD_SIZE: usize = 4;
/// Part of the size of a piece that tells it is noise.
const JUNK: u32 = 1 << 31;
/// The noise starts again at each multiple of this size on the disc.
const JUNK_PERIOD: u64 = 0x8000;

/// Puts back the noise of a group that starts at `offset` on the disc, whose content has `size` bytes.
pub(super) fn unpack(packed: ByteView, offset: u64, size: usize) -> Result<Vec<u8>, OutOfBounds> {
    let mut content = Vec::with_capacity(size);
    let mut position = 0;
    while content.len() < size && position < packed.len() {
        let header = packed.u32(position)?;
        position += WORD_SIZE;
        let length = ((header & !JUNK) as usize).min(size - content.len());
        if header & JUNK == 0 {
            content.extend_from_slice(packed.slice(position, length)?);
            position += length;
            continue;
        }
        let mut seed = [0; SEED_LENGTH];
        for (index, number) in seed.iter_mut().enumerate() {
            *number = packed.u32(position + index * WORD_SIZE)?;
        }
        position += SEED_LENGTH * WORD_SIZE;
        let skipped = ((offset + content.len() as u64) % JUNK_PERIOD) as usize;
        content.extend(JunkGenerator::new(seed).skip(skipped).take(length));
    }
    Ok(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the noise at 0x600000 of a disc named GALE starts from.
    const SEED: [u32; SEED_LENGTH] = [
        0x745a_1e8d,
        0xfdc7_9577,
        0x9fe4_f85f,
        0xb0a2_a3c7,
        0xa350_5e97,
        0x51d2_e801,
        0xe524_a172,
        0x5c24_846d,
        0x2312_9446,
        0x9899_88e2,
        0x45c7_1ef3,
        0x6057_c29c,
        0x911b_590a,
        0xddd8_01ca,
        0x5dcc_8e1c,
        0x4de9_3d3d,
        0x8889_2364,
    ];
    /// The first bytes of this noise.
    const NOISE: [u8; 16] = [
        0xe9, 0x47, 0x67, 0xbd, 0x41, 0x50, 0x4d, 0x5d, 0x61, 0x48, 0xb1, 0x99, 0xa0, 0x12, 0x0c, 0xba,
    ];

    fn packed(plain: &[u8], junk: u32) -> Vec<u8> {
        let mut packed = (plain.len() as u32).to_be_bytes().to_vec();
        packed.extend(plain);
        packed.extend((junk | JUNK).to_be_bytes());
        packed.extend(SEED.iter().flat_map(|number| number.to_be_bytes()));
        packed
    }

    #[test]
    fn the_noise_is_the_one_of_the_discs() {
        let packed = packed(&[], 16);
        assert_eq!(unpack(ByteView::new(&packed), 0x60_0000, 16), Ok(NOISE.to_vec()));
    }

    #[test]
    fn the_noise_goes_on_from_its_place_on_the_disc() {
        let packed = packed(b"plain", 11);
        let content = unpack(ByteView::new(&packed), 0x60_0000, 16).expect("a whole group");
        assert_eq!((&content[..5], &content[5..]), (b"plain".as_slice(), &NOISE[5..]));
    }

    #[test]
    fn a_piece_that_overruns_is_an_error() {
        let packed = [0, 0, 0, 9, 1];
        assert!(unpack(ByteView::new(&packed), 0, 9).is_err());
    }
}
