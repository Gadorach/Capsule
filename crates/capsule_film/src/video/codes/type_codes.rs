use super::super::bits::Code;

/// What is told about a macroblock.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::video) struct MacroblockType {
    /// Whether it is made of nothing else.
    pub(in crate::video) is_intra: bool,
    /// Whether it follows the picture before.
    pub(in crate::video) has_forward: bool,
    /// Whether it follows the picture after.
    pub(in crate::video) has_backward: bool,
    /// Whether the blocks that change are listed.
    pub(in crate::video) has_pattern: bool,
    /// Whether the scale of the quantiser changes.
    pub(in crate::video) has_quantiser: bool,
}

impl MacroblockType {
    const NOTHING: Self = Self {
        is_intra: false,
        has_forward: false,
        has_backward: false,
        has_pattern: false,
        has_quantiser: false,
    };
    const INTRA: Self = Self {
        is_intra: true,
        ..Self::NOTHING
    };
    const FORWARD: Self = Self {
        has_forward: true,
        ..Self::NOTHING
    };
    const BACKWARD: Self = Self {
        has_backward: true,
        ..Self::NOTHING
    };
    const BOTH: Self = Self {
        has_forward: true,
        ..Self::BACKWARD
    };
    const PATTERN: Self = Self {
        has_pattern: true,
        ..Self::NOTHING
    };

    const fn changing(self) -> Self {
        Self {
            has_pattern: true,
            ..self
        }
    }

    const fn rescaled(self) -> Self {
        Self {
            has_quantiser: true,
            ..self
        }
    }
}

/// Table 2-B.2a of the standard.
pub(super) const INTRA_TYPE_CODES: &[Code<MacroblockType>] = &[
    ("1", MacroblockType::INTRA),
    ("01", MacroblockType::INTRA.rescaled()),
];

/// Table 2-B.2b of the standard.
pub(super) const PREDICTED_TYPE_CODES: &[Code<MacroblockType>] = &[
    ("1", MacroblockType::FORWARD.changing()),
    ("01", MacroblockType::PATTERN),
    ("001", MacroblockType::FORWARD),
    ("00001", MacroblockType::PATTERN.rescaled()),
    ("00010", MacroblockType::FORWARD.changing().rescaled()),
    ("00011", MacroblockType::INTRA),
    ("000001", MacroblockType::INTRA.rescaled()),
];

/// Table 2-B.2c of the standard.
pub(super) const BIDIRECTIONAL_TYPE_CODES: &[Code<MacroblockType>] = &[
    ("10", MacroblockType::BOTH),
    ("11", MacroblockType::BOTH.changing()),
    ("010", MacroblockType::BACKWARD),
    ("011", MacroblockType::BACKWARD.changing()),
    ("0010", MacroblockType::FORWARD),
    ("0011", MacroblockType::FORWARD.changing()),
    ("00010", MacroblockType::BOTH.changing().rescaled()),
    ("00011", MacroblockType::INTRA),
    ("000001", MacroblockType::INTRA.rescaled()),
    ("000010", MacroblockType::BACKWARD.changing().rescaled()),
    ("000011", MacroblockType::FORWARD.changing().rescaled()),
];
