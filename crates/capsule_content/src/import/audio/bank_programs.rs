use capsule_disc::bytes::{ByteView, OutOfBounds};

/// Position of the last index in a table of the description of a bank.
const LAST_INDEX: usize = 0x08;
/// Position of the first record in a table.
const RECORDS: usize = 0x10;

const OFFSET_SIZE: usize = 4;
/// Offset of a program that does not exist.
const NO_PROGRAM: i32 = -1;
const HEAD_SIZE: usize = 8;

const PIECE_SIZE: usize = 14;
const PIECE_LOW_NOTE: usize = 2;
const PIECE_HIGH_NOTE: usize = 3;
const PIECE_PAN: usize = 9;
const PIECE_SAMPLE: usize = 12;

const SAMPLE_SIZE: usize = 12;
const SAMPLE_INFORMATION: usize = 10;

/// The part of the envelope that tells how fast the sound fades once it is ended.
const RELEASE: u32 = 0x3f;

/// Place in the middle, between 0 on the left and the highest one on the right.
const MIDDLE: u8 = 64;
const RIGHT: u8 = 127;

/// A recording that a note of a program plays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct BankPiece {
    /// Position of the recording in the description of the bank.
    pub(super) recording: usize,
    /// Its place from the left, -1, to the right, 1.
    pub(super) pan: f32,
    /// How fast it fades, as a position in a table of the executable.
    pub(super) release: u32,
}

/// The programs of a bank.
#[derive(Debug, Clone, Copy)]
pub(super) struct BankPrograms<'a> {
    /// The table of the programs.
    pub(super) programs: ByteView<'a>,
    /// The table of the samples.
    pub(super) samples: ByteView<'a>,
}

impl BankPrograms<'_> {
    /// What a note of a program plays.
    pub(super) fn pieces(&self, program: u8, note: u8) -> Result<Vec<BankPiece>, OutOfBounds> {
        let program = usize::from(program);
        if program > self.programs.size(LAST_INDEX)? {
            return Ok(Vec::new());
        }
        let field = RECORDS + program * OFFSET_SIZE;
        if self.programs.i32(field)? == NO_PROGRAM {
            return Ok(Vec::new());
        }
        let program = self.programs.tail(self.programs.size(field)?)?;
        let mut pieces = Vec::new();
        for index in 0..usize::from(program.u8(0)?) {
            let piece = program.tail(HEAD_SIZE + index * PIECE_SIZE)?;
            if (piece.u8(PIECE_LOW_NOTE)?..=piece.u8(PIECE_HIGH_NOTE)?).contains(&note) {
                let sample = usize::from(piece.u16(PIECE_SAMPLE)?);
                let sample = self.samples.tail(RECORDS + sample * SAMPLE_SIZE)?;
                pieces.push(BankPiece {
                    recording: sample.u16(SAMPLE_INFORMATION)?.into(),
                    pan: place(piece.u8(PIECE_PAN)?),
                    release: sample.u32(0)? & RELEASE,
                });
            }
        }
        Ok(pieces)
    }
}

/// Turns a place of the disc into one from -1 to 1.
fn place(pan: u8) -> f32 {
    let distance = f32::from(pan) - f32::from(MIDDLE);
    let farthest = if pan < MIDDLE { MIDDLE } else { RIGHT - MIDDLE };
    distance / f32::from(farthest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_plays_the_pieces_that_cover_it() {
        let mut programs = [0; RECORDS + 2 * OFFSET_SIZE + HEAD_SIZE + 2 * PIECE_SIZE];
        programs[LAST_INDEX + 3] = 1;
        programs[RECORDS..RECORDS + OFFSET_SIZE].fill(0xff);
        programs[RECORDS + OFFSET_SIZE + 3] = 0x18;
        programs[0x18] = 2;
        let pieces = 0x18 + HEAD_SIZE;
        programs[pieces..pieces + PIECE_SIZE].copy_from_slice(&[0, 0, 10, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        programs[pieces + PIECE_SIZE..].copy_from_slice(&[0, 0, 20, 30, 0, 0, 0, 0, 0, 127, 0, 0, 0, 1]);
        let mut samples = [0; RECORDS + 2 * SAMPLE_SIZE];
        samples[RECORDS + SAMPLE_SIZE + 3] = 0xc5;
        samples[RECORDS + SAMPLE_SIZE + SAMPLE_INFORMATION + 1] = 9;
        let bank = BankPrograms {
            programs: ByteView::new(&programs),
            samples: ByteView::new(&samples),
        };
        let left = BankPiece {
            recording: 0,
            pan: -1.0,
            release: 0,
        };
        let right = BankPiece {
            recording: 9,
            pan: 1.0,
            release: 5,
        };
        assert_eq!(bank.pieces(1, 10), Ok(vec![left]));
        assert_eq!(bank.pieces(1, 20), Ok(vec![left, right]));
        assert_eq!(bank.pieces(0, 20), Ok(Vec::new()));
        assert_eq!(bank.pieces(2, 20), Ok(Vec::new()));
    }

    #[test]
    fn places_go_from_one_side_to_the_other() {
        assert_eq!([0, 32, 64, 127].map(place), [-1.0, -0.5, 0.0, 1.0]);
    }
}
