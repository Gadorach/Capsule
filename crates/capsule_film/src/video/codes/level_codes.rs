use super::super::bits::Code;

/// Number of bits of the change of the level of a block of brightness.
///
/// Table 2-B.5a of the standard, with the longer codes MPEG-2 adds for the finer levels.
pub(super) const BRIGHTNESS_LEVEL_CODES: &[Code<u8>] = &[
    ("00", 1),
    ("01", 2),
    ("100", 0),
    ("101", 3),
    ("110", 4),
    ("1110", 5),
    ("11110", 6),
    ("111110", 7),
    ("1111110", 8),
    ("11111110", 9),
    ("111111110", 10),
    ("111111111", 11),
];

/// Number of bits of the change of the level of a block of colour.
///
/// Table 2-B.5b of the standard, with the longer codes MPEG-2 adds for the finer levels.
pub(super) const COLOUR_LEVEL_CODES: &[Code<u8>] = &[
    ("00", 0),
    ("01", 1),
    ("10", 2),
    ("110", 3),
    ("1110", 4),
    ("11110", 5),
    ("111110", 6),
    ("1111110", 7),
    ("11111110", 8),
    ("111111110", 9),
    ("1111111110", 10),
    ("1111111111", 11),
];
