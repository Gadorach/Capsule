use super::motion_vector::VectorTrack;
use super::prediction::{COLOUR_MACROBLOCK, MACROBLOCK, predict};
use crate::video::PictureError;
use crate::video::bits::BitReader;
use crate::video::block::{Block, Quantiser};
use crate::video::codes::{AddressStep, MacroblockType, PictureCodes};
use crate::video::frame::{FilmFrame, Plane};
use crate::video::header::{LevelPrecision, PictureHeader, PictureKind, SequenceHeader};

const SCALE_BITS: u32 = 5;
/// Size of what a slice can add before its macroblocks.
const ADDITION_BITS: u32 = 8;
/// Zeros that no macroblock starts with, and that end a slice.
const END_BITS: u32 = 23;

/// Number of blocks of a macroblock, and of those that are its brightness.
const BLOCK_COUNT: usize = 6;
const BRIGHTNESS_BLOCKS: usize = 4;
const EVERY_BLOCK: u8 = (1 << BLOCK_COUNT) - 1;
/// Number of planes, each one having its own average level.
const PLANE_COUNT: usize = 3;

/// What the slices of a picture are read with.
#[derive(Debug, Clone, Copy)]
pub(in crate::video) struct SliceSource<'a> {
    pub(in crate::video) codes: &'a PictureCodes,
    pub(in crate::video) sequence: &'a SequenceHeader,
    pub(in crate::video) picture: &'a PictureHeader,
    pub(in crate::video) precision: LevelPrecision,
    /// The picture before, if there is one.
    pub(in crate::video) before: Option<&'a FilmFrame>,
    /// The picture after, if there is one.
    pub(in crate::video) after: Option<&'a FilmFrame>,
}

/// Decodes a slice.
#[derive(Debug)]
pub(in crate::video) struct SliceDecoder<'a> {
    source: SliceSource<'a>,
    bits: BitReader<'a>,
    frame: &'a mut FilmFrame,
    /// Number of macroblocks in a row, and of rows.
    macroblocks: [usize; 2],
    scale: i32,
    forward: VectorTrack,
    backward: VectorTrack,
    /// The last average levels, plane after plane.
    levels: [i32; PLANE_COUNT],
    /// What the last macroblock was.
    last: MacroblockType,
}

impl<'a> SliceDecoder<'a> {
    pub(in crate::video) fn new(
        source: SliceSource<'a>,
        content: &'a [u8],
        frame: &'a mut FilmFrame,
    ) -> Self {
        Self {
            bits: BitReader::new(content),
            macroblocks: [frame.brightness.width, frame.brightness.height].map(|length| length / MACROBLOCK),
            frame,
            scale: 0,
            forward: VectorTrack::new(source.picture.forward),
            backward: VectorTrack::new(source.picture.backward),
            levels: [source.precision.middle(); PLANE_COUNT],
            last: MacroblockType::default(),
            source,
        }
    }

    /// Decodes the slice that starts at a row of macroblocks.
    pub(in crate::video) fn run(mut self, row: usize) -> Result<(), PictureError> {
        self.scale = self.bits.read(SCALE_BITS) as i32;
        while self.bits.read_flag() {
            self.bits.skip(ADDITION_BITS);
        }
        // The first step of a slice goes from before its first macroblock, over some that another one has.
        let mut address = row * self.macroblocks[0] + self.step()?;
        loop {
            self.decode(address - 1)?;
            if self.bits.is_past_end() {
                return Err(PictureError::Truncated);
            }
            if self.bits.peek(END_BITS) == 0 {
                return Ok(());
            }
            let step = self.step()?;
            for skipped in address..address + step - 1 {
                self.skip(skipped)?;
            }
            address += step;
        }
    }

    /// Number of macroblocks from the last one to the next.
    fn step(&mut self) -> Result<usize, PictureError> {
        let mut long = 0;
        loop {
            match self.bits.read_code(&self.source.codes.addresses)? {
                AddressStep::Ahead(count) => return Ok(long + usize::from(count)),
                AddressStep::Filling => {}
                AddressStep::Long => long += AddressStep::LONG,
            }
        }
    }

    /// Fills a macroblock that is like the one it comes from.
    fn skip(&mut self, address: usize) -> Result<(), PictureError> {
        self.reset_levels();
        if self.source.picture.kind == PictureKind::Predicted {
            self.forward.reset();
            self.last = MacroblockType {
                has_forward: true,
                ..MacroblockType::default()
            };
        }
        self.predict(self.place(address)?)
    }

    fn decode(&mut self, address: usize) -> Result<(), PictureError> {
        let macroblock = self.place(address)?;
        let codes = self.source.codes;
        let kind = self.source.picture.kind;
        self.last = self.bits.read_code(codes.types(kind))?;
        if self.last.has_quantiser {
            self.scale = self.bits.read(SCALE_BITS) as i32;
        }
        if self.last.is_intra {
            self.forward.reset();
            self.backward.reset();
        } else {
            self.reset_levels();
            if self.last.has_forward {
                self.forward.read(&mut self.bits, codes)?;
            } else if kind == PictureKind::Predicted {
                // Only what changes is told: the rest comes from the same place.
                self.forward.reset();
                self.last.has_forward = true;
            }
            if self.last.has_backward {
                self.backward.read(&mut self.bits, codes)?;
            }
            self.predict(macroblock)?;
        }
        let pattern = if self.last.has_pattern {
            self.bits.read_code(&codes.patterns)?
        } else if self.last.is_intra {
            EVERY_BLOCK
        } else {
            0
        };
        for index in (0..BLOCK_COUNT).filter(|index| pattern >> (BLOCK_COUNT - 1 - index) & 1 == 1) {
            self.decode_block(macroblock, index)?;
        }
        Ok(())
    }

    fn decode_block(&mut self, macroblock: [usize; 2], index: usize) -> Result<(), PictureError> {
        let SliceSource { codes, sequence, .. } = self.source;
        let quantiser = |matrix| Quantiser {
            scale: self.scale,
            matrix,
        };
        if self.last.is_intra {
            let quantiser = quantiser(&sequence.intra_matrix);
            let average = self.average(index)?;
            let block = Block::read_whole(&mut self.bits, codes, quantiser, average)?;
            let (plane, corner) = square(self.frame, macroblock, index);
            block.replace(plane, corner)
        } else {
            let quantiser = quantiser(&sequence.change_matrix);
            let block = Block::read_change(&mut self.bits, codes, quantiser)?;
            let (plane, corner) = square(self.frame, macroblock, index);
            block.change(plane, corner)
        }
    }

    /// The first coefficient of a block that is made of nothing else.
    fn average(&mut self, index: usize) -> Result<i32, PictureError> {
        let SliceSource { codes, precision, .. } = self.source;
        let table = if index < BRIGHTNESS_BLOCKS {
            &codes.brightness_levels
        } else {
            &codes.colour_levels
        };
        let size = u32::from(self.bits.read_code(table)?);
        let level = &mut self.levels[(index + 1).saturating_sub(BRIGHTNESS_BLOCKS)];
        if size > 0 {
            let change = self.bits.read(size) as i32;
            // The first bit of a change is its sign.
            let is_positive = change >> (size - 1) == 1;
            *level += if is_positive {
                change
            } else {
                change + 1 - (1 << size)
            };
        }
        Ok(*level * precision.step())
    }

    const fn reset_levels(&mut self) {
        self.levels = [self.source.precision.middle(); PLANE_COUNT];
    }

    /// Copies a macroblock from the pictures it comes from.
    fn predict(&mut self, macroblock: [usize; 2]) -> Result<(), PictureError> {
        let SliceSource {
            picture,
            before,
            after,
            ..
        } = self.source;
        let forward = match picture.kind {
            PictureKind::Bidirectional => before,
            PictureKind::Intra | PictureKind::Predicted => after,
        };
        if !self.last.has_forward && !self.last.has_backward {
            return Err(PictureError::MissingReference);
        }
        if self.last.has_forward {
            let source = forward.ok_or(PictureError::MissingReference)?;
            predict(source, self.frame, macroblock, self.forward.vector(), false)?;
        }
        if self.last.has_backward {
            let source = after.ok_or(PictureError::MissingReference)?;
            let is_averaged = self.last.has_forward;
            predict(
                source,
                self.frame,
                macroblock,
                self.backward.vector(),
                is_averaged,
            )?;
        }
        Ok(())
    }

    /// Column and row of a macroblock.
    const fn place(&self, address: usize) -> Result<[usize; 2], PictureError> {
        let [columns, rows] = self.macroblocks;
        let (column, row) = (address % columns, address / columns);
        if row < rows {
            Ok([column, row])
        } else {
            Err(PictureError::BlockOutside)
        }
    }
}

/// The plane of a block of a macroblock, and its upper left corner there.
fn square(frame: &mut FilmFrame, macroblock: [usize; 2], index: usize) -> (&mut Plane, [usize; 2]) {
    let [column, row] = macroblock;
    if index < BRIGHTNESS_BLOCKS {
        let half = MACROBLOCK / 2;
        let corner = [
            column * MACROBLOCK + index % 2 * half,
            row * MACROBLOCK + index / 2 * half,
        ];
        return (&mut frame.brightness, corner);
    }
    let plane = if index == BRIGHTNESS_BLOCKS {
        &mut frame.blue
    } else {
        &mut frame.red
    };
    (plane, macroblock.map(|place| place * COLOUR_MACROBLOCK))
}
