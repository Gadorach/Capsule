use serde::{Deserialize, Serialize};

use super::Absence;

/// What a part a borg holds shows of its model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ShownPart {
    /// A part of the model.
    Part(usize),
    /// Nothing at all.
    Nothing(Absence),
}

impl ShownPart {
    /// A part that is not there.
    pub const NOTHING: Self = Self::Nothing(Absence::Nothing);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_part_shows_another_one_or_nothing() {
        let written = "left = 3\nright = \"nothing\"\n";
        let read: BTreeMap<String, ShownPart> = toml::from_str(written).expect("valid parts");
        assert_eq!(read["left"], ShownPart::Part(3));
        assert_eq!(read["right"], ShownPart::NOTHING);
        assert_eq!(toml::to_string(&read).expect("valid parts"), written);
        assert!(toml::from_str::<BTreeMap<String, ShownPart>>("left = \"all\"").is_err());
    }
}
