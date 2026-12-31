use super::super::bits::Code;

/// How far a macroblock is from the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::video) enum AddressStep {
    /// This many macroblocks ahead.
    Ahead(u8),
    /// Nothing: the code only fills the stream.
    Filling,
    /// As far as a code can tell, the next code saying how much further.
    Long,
}

impl AddressStep {
    /// How far a long step goes before the next code.
    pub(in crate::video) const LONG: usize = 33;
}

/// Table 2-B.1 of the standard.
pub(super) const ADDRESS_CODES: &[Code<AddressStep>] = &[
    ("1", AddressStep::Ahead(1)),
    ("010", AddressStep::Ahead(3)),
    ("011", AddressStep::Ahead(2)),
    ("0010", AddressStep::Ahead(5)),
    ("0011", AddressStep::Ahead(4)),
    ("00010", AddressStep::Ahead(7)),
    ("00011", AddressStep::Ahead(6)),
    ("0000110", AddressStep::Ahead(9)),
    ("0000111", AddressStep::Ahead(8)),
    ("00000110", AddressStep::Ahead(15)),
    ("00000111", AddressStep::Ahead(14)),
    ("00001000", AddressStep::Ahead(13)),
    ("00001001", AddressStep::Ahead(12)),
    ("00001010", AddressStep::Ahead(11)),
    ("00001011", AddressStep::Ahead(10)),
    ("0000010010", AddressStep::Ahead(21)),
    ("0000010011", AddressStep::Ahead(20)),
    ("0000010100", AddressStep::Ahead(19)),
    ("0000010101", AddressStep::Ahead(18)),
    ("0000010110", AddressStep::Ahead(17)),
    ("0000010111", AddressStep::Ahead(16)),
    ("00000001000", AddressStep::Long),
    ("00000001111", AddressStep::Filling),
    ("00000011000", AddressStep::Ahead(33)),
    ("00000011001", AddressStep::Ahead(32)),
    ("00000011010", AddressStep::Ahead(31)),
    ("00000011011", AddressStep::Ahead(30)),
    ("00000011100", AddressStep::Ahead(29)),
    ("00000011101", AddressStep::Ahead(28)),
    ("00000011110", AddressStep::Ahead(27)),
    ("00000011111", AddressStep::Ahead(26)),
    ("00000100000", AddressStep::Ahead(25)),
    ("00000100001", AddressStep::Ahead(24)),
    ("00000100010", AddressStep::Ahead(23)),
    ("00000100011", AddressStep::Ahead(22)),
];
