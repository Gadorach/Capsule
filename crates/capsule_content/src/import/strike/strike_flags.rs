use std::collections::BTreeSet;

use super::{ConditionBinding, FlagWord, ResistanceBinding};
use crate::import::BorgKind;

/// The two words of flags of a strike, or those of what a borg withstands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::import) struct StrikeFlags {
    pub(in crate::import) first: u16,
    pub(in crate::import) second: u16,
}

impl StrikeFlags {
    /// Whether a flag is there.
    pub(in crate::import) const fn has(self, word: FlagWord, flag: u16) -> bool {
        let word = match word {
            FlagWord::First => self.first,
            FlagWord::Second => self.second,
        };
        word & flag != 0
    }

    /// Names of what a borg with these flags withstands.
    pub(in crate::import) fn withstood(
        self,
        borg: BorgKind,
        conditions: &[ConditionBinding],
        others: &[ResistanceBinding],
    ) -> BTreeSet<String> {
        let conditions = conditions
            .iter()
            .filter(|binding| self.has(binding.word, binding.flag) || binding.ignored_by.contains(&borg))
            .map(|binding| &binding.gives);
        let others = others
            .iter()
            .filter(|binding| self.has(binding.word, binding.flag))
            .map(|binding| &binding.name);
        conditions.chain(others).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::ConditionReceiver;
    use super::*;

    #[test]
    fn each_word_has_its_own_flags() {
        let flags = StrikeFlags {
            first: 0x0100,
            second: 0x0004,
        };
        assert!(flags.has(FlagWord::First, 0x0100));
        assert!(flags.has(FlagWord::Second, 0x0004));
        assert!(!flags.has(FlagWord::First, 0x0004));
    }

    const ROBOT: BorgKind = BorgKind {
        family: 6,
        variant: 0,
    };
    const IMMUNE: BorgKind = BorgKind {
        family: 8,
        variant: 5,
    };

    #[test]
    fn a_borg_withstands_what_its_flags_name() {
        let slowed = ConditionBinding {
            gives: "slowed".to_owned(),
            word: FlagWord::Second,
            flag: 0x0004,
            to: ConditionReceiver::Struck,
            level: 2,
            is_scaled: false,
            only_touches: false,
            ignored_by: vec![IMMUNE],
        };
        let healing = ResistanceBinding {
            name: "healing".to_owned(),
            word: FlagWord::First,
            flag: 0x0002,
        };
        let flags = StrikeFlags {
            first: 0x0002,
            second: 0x0004,
        };
        let (conditions, others) = ([slowed], [healing]);
        let withstood = |flags: StrikeFlags, borg| flags.withstood(borg, &conditions, &others);
        let both = ["healing", "slowed"].map(str::to_owned).into();
        assert_eq!(withstood(flags, ROBOT), both);
        let healing_only = StrikeFlags { second: 0, ..flags };
        assert_eq!(withstood(healing_only, ROBOT).len(), 1);
        assert_eq!(withstood(healing_only, IMMUNE), both);
    }
}
