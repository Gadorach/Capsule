/// Byte that fills the beginning of a packet.
const FILLING: u8 = 0xff;
/// Mark of the size of the buffer of the decoder, which takes two bytes.
const BUFFER_MASK: u8 = 0xc0;
const BUFFER_MARK: u8 = 0x40;
const BUFFER_SIZE: usize = 2;
/// Marks of the moments of a packet: none, the one it is shown at, or this one with the one it is decoded at.
const MOMENT_MASK: u8 = 0xf0;
const SHOWN_MARK: u8 = 0x20;
const SHOWN_SIZE: usize = 5;
const DECODED_MARK: u8 = 0x30;
const DECODED_SIZE: usize = 10;
const NO_MOMENT: u8 = 0x0f;

/// What a packet is a part of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketKind {
    /// The pictures.
    Pictures,
    /// The sound.
    Sound,
}

/// A part of the pictures or of the sound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    /// What it is a part of.
    pub kind: PacketKind,
    /// The part itself.
    pub content: Vec<u8>,
}

/// Length of what comes before the content of a packet, or nothing when it is damaged.
pub(super) fn header_length(packet: &[u8]) -> Option<usize> {
    let mut position = packet.iter().position(|byte| *byte != FILLING)?;
    if packet[position] & BUFFER_MASK == BUFFER_MARK {
        position += BUFFER_SIZE;
    }
    let mark = *packet.get(position)?;
    let length = match mark & MOMENT_MASK {
        SHOWN_MARK => SHOWN_SIZE,
        DECODED_MARK => DECODED_SIZE,
        _ if mark == NO_MOMENT => 1,
        _ => return None,
    };
    let end = position + length;
    (end <= packet.len()).then_some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_content_starts_after_the_moments() {
        assert_eq!(header_length(&[0x0f, 1, 2]), Some(1));
        assert_eq!(header_length(&[0xff, 0xff, 0x60, 0x2e, 0x0f, 9]), Some(5));
        assert_eq!(header_length(&[0x40, 4, 0x21, 0, 1, 0, 1, 0x80]), Some(7));
        assert_eq!(header_length(&[0x31, 0, 1, 0, 1, 0x11, 0, 1, 0, 1, 7]), Some(10));
        assert_eq!(header_length(&[0x31, 0, 1]), None);
        assert_eq!(header_length(&[0xff, 0xff]), None);
        assert_eq!(header_length(&[0x80, 0]), None);
    }
}
