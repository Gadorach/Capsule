/// Where a channel is among the bits of a packed colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PackedChannel {
    /// Place of its lowest bit.
    pub lowest_bit: u32,
    /// How many bits it has.
    pub bits: u32,
}

impl PackedChannel {
    /// Its value in a packed colour, as it is written.
    pub(crate) const fn number(self, packed: u32) -> u8 {
        ((packed >> self.lowest_bit) & ((1 << self.bits) - 1)) as u8
    }

    /// The bits it has in a packed colour, those that a value has too many being dropped.
    pub(crate) const fn packed(self, value: u8) -> u32 {
        ((value as u32) >> (u8::BITS - self.bits)) << self.lowest_bit
    }

    /// Its value in a packed colour, widened to eight bits by repeating its pattern.
    pub(crate) const fn read(self, packed: u32) -> u8 {
        let mut wide = self.number(packed) << (u8::BITS - self.bits);
        let mut filled = self.bits;
        while filled < u8::BITS {
            wide |= wide >> filled;
            filled *= 2;
        }
        wide
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_channels_stay_full() {
        for bits in 1..=8 {
            let channel = PackedChannel { lowest_bit: 0, bits };
            assert_eq!(channel.read(u32::MAX), 0xff, "{bits} bits");
            assert_eq!(channel.read(0), 0);
        }
    }

    #[test]
    fn a_channel_ignores_the_others() {
        let channel = PackedChannel {
            lowest_bit: 4,
            bits: 4,
        };
        assert_eq!(channel.read(0xf0f), 0);
        assert_eq!(channel.read(0x0a0), 0xaa);
        assert_eq!(channel.number(0x0a0), 0x0a);
        assert_eq!(channel.packed(0xaf), 0x0a0);
    }
}
