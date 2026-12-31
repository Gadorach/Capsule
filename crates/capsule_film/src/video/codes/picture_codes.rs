use super::address_codes::{ADDRESS_CODES, AddressStep};
use super::coefficient_codes::{COEFFICIENT_CODES, Coefficient};
use super::level_codes::{BRIGHTNESS_LEVEL_CODES, COLOUR_LEVEL_CODES};
use super::motion_codes::MOTION_CODES;
use super::pattern_codes::PATTERN_CODES;
use super::type_codes::{BIDIRECTIONAL_TYPE_CODES, INTRA_TYPE_CODES, MacroblockType, PREDICTED_TYPE_CODES};
use crate::video::bits::CodeTable;
use crate::video::header::PictureKind;

/// Every code of the standard, ready to be read.
#[derive(Debug)]
pub(in crate::video) struct PictureCodes {
    pub(in crate::video) addresses: CodeTable<AddressStep>,
    pub(in crate::video) patterns: CodeTable<u8>,
    pub(in crate::video) motions: CodeTable<i8>,
    pub(in crate::video) brightness_levels: CodeTable<u8>,
    pub(in crate::video) colour_levels: CodeTable<u8>,
    pub(in crate::video) coefficients: CodeTable<Coefficient>,
    intra_types: CodeTable<MacroblockType>,
    predicted_types: CodeTable<MacroblockType>,
    bidirectional_types: CodeTable<MacroblockType>,
}

impl PictureCodes {
    pub(in crate::video) fn new() -> Self {
        Self {
            addresses: CodeTable::new(ADDRESS_CODES),
            patterns: CodeTable::new(PATTERN_CODES),
            motions: CodeTable::new(MOTION_CODES),
            brightness_levels: CodeTable::new(BRIGHTNESS_LEVEL_CODES),
            colour_levels: CodeTable::new(COLOUR_LEVEL_CODES),
            coefficients: CodeTable::new(COEFFICIENT_CODES),
            intra_types: CodeTable::new(INTRA_TYPE_CODES),
            predicted_types: CodeTable::new(PREDICTED_TYPE_CODES),
            bidirectional_types: CodeTable::new(BIDIRECTIONAL_TYPE_CODES),
        }
    }

    /// What the macroblocks of a kind of picture can be.
    pub(in crate::video) const fn types(&self, kind: PictureKind) -> &CodeTable<MacroblockType> {
        match kind {
            PictureKind::Intra => &self.intra_types,
            PictureKind::Predicted => &self.predicted_types,
            PictureKind::Bidirectional => &self.bidirectional_types,
        }
    }
}
