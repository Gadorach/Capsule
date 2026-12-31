use std::io::{ErrorKind, Read};

use super::packet::header_length;
use super::{Packet, PacketKind};
use crate::FilmError;

const CODE_SIZE: usize = 4;
const END: u32 = 0x1b9;
const PACK: u32 = 0x1ba;
/// Codes of the parts that say how long they are.
const FIRST_PACKET: u32 = 0x1bb;
const LAST_PACKET: u32 = 0x1ff;
const LENGTH_SIZE: usize = 2;
/// Codes of the first sound and of the first pictures of a file, the only ones that are read.
const SOUND: u32 = 0x1c0;
const PICTURES: u32 = 0x1e0;
/// What a pack has after its code.
const PACK_SIZE: usize = 8;
const VERSION_MASK: u8 = 0xf0;
const FIRST_VERSION: u8 = 0x20;

/// Reads an MPEG-1 program stream, one packet after the other.
#[derive(Debug)]
pub struct ProgramStream<Source>(Source);

impl<Source: Read> ProgramStream<Source> {
    /// Starts at the beginning of a file.
    pub const fn new(source: Source) -> Self {
        Self(source)
    }

    /// The next packet of pictures or of sound, or nothing at the end.
    ///
    /// # Errors
    /// Fails when the file cannot be read, is damaged or is of another kind.
    pub fn next_packet(&mut self) -> Result<Option<Packet>, FilmError> {
        while let Some(code) = self.code()? {
            match code {
                END => break,
                PACK => {
                    let pack: [u8; PACK_SIZE] = self.bytes()?;
                    if pack[0] & VERSION_MASK != FIRST_VERSION {
                        return Err(FilmError::UnsupportedVersion);
                    }
                }
                FIRST_PACKET..=LAST_PACKET => {
                    let length = u16::from_be_bytes(self.bytes::<LENGTH_SIZE>()?);
                    let mut content = vec![0; length.into()];
                    self.0.read_exact(&mut content).map_err(FilmError::Unreadable)?;
                    let kind = match code {
                        SOUND => PacketKind::Sound,
                        PICTURES => PacketKind::Pictures,
                        _ => continue,
                    };
                    let start = header_length(&content).ok_or(FilmError::DamagedPacket)?;
                    content.drain(..start);
                    return Ok(Some(Packet { kind, content }));
                }
                code => return Err(FilmError::UnknownPart { code }),
            }
        }
        Ok(None)
    }

    /// The code the next part begins with, or nothing at the end of the file.
    fn code(&mut self) -> Result<Option<u32>, FilmError> {
        let mut code = [0; CODE_SIZE];
        match self.0.read_exact(&mut code) {
            Ok(()) => Ok(Some(u32::from_be_bytes(code))),
            Err(error) if error.kind() == ErrorKind::UnexpectedEof => Ok(None),
            Err(error) => Err(FilmError::Unreadable(error)),
        }
    }

    fn bytes<const COUNT: usize>(&mut self) -> Result<[u8; COUNT], FilmError> {
        let mut bytes = [0; COUNT];
        self.0.read_exact(&mut bytes).map_err(FilmError::Unreadable)?;
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(code: u32, content: &[u8]) -> Vec<u8> {
        let mut part = code.to_be_bytes().to_vec();
        part.extend((content.len() as u16).to_be_bytes());
        part.extend(content);
        part
    }

    #[test]
    fn only_the_pictures_and_the_sound_are_given() {
        let mut file = PACK.to_be_bytes().to_vec();
        file.extend([0x21, 0, 1, 0, 1, 0x80, 0, 1]);
        file.extend(part(0x1be, &[0x0f; 9]));
        file.extend(part(SOUND, &[0x0f, 5, 6]));
        file.extend(part(PICTURES, &[0xff, 0x0f, 7]));
        file.extend(END.to_be_bytes());
        file.extend([1, 2, 3, 4]);
        let mut stream = ProgramStream::new(file.as_slice());
        let mut next = || stream.next_packet().expect("a packet");
        let sound = Packet {
            kind: PacketKind::Sound,
            content: vec![5, 6],
        };
        let pictures = Packet {
            kind: PacketKind::Pictures,
            content: vec![7],
        };
        assert_eq!([next(), next(), next()], [Some(sound), Some(pictures), None]);
    }

    #[test]
    fn another_file_is_refused() {
        let refusal = |file: &[u8]| ProgramStream::new(file).next_packet().expect_err("a refusal");
        assert!(matches!(
            refusal(b"RIFF\0\0\0\0"),
            FilmError::UnknownPart { code: 0x5249_4646 }
        ));
        assert!(matches!(
            refusal(&[0, 0, 1, 0xba, 0x44, 0, 0, 0, 0, 0, 0, 0]),
            FilmError::UnsupportedVersion
        ));
        assert!(matches!(
            refusal(&[0, 0, 1, 0xc0, 0, 9, 1]),
            FilmError::Unreadable(_)
        ));
    }
}
