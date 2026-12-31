use std::cmp::Ordering;

use super::instruction::Instruction;

/// How a number compares to another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Comparison {
    Less,
    Greater,
    Equal,
}

/// When an instruction acts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum When {
    Always,
    /// When the comparison gives this result.
    Is(Comparison),
    /// When the comparison gives another result.
    IsNot(Comparison),
}

impl When {
    /// Values of the first field of a condition, without its hint.
    const HINT: u32 = 1;
    const IF_NOT: u32 = 4;
    const IF: u32 = 12;
    const ALWAYS: u32 = 20;

    /// Reads the condition of an instruction, or nothing when it is not about a comparison.
    pub(super) const fn of(instruction: Instruction) -> Option<Self> {
        const LESS: u32 = 0;
        const GREATER: u32 = 1;
        const EQUAL: u32 = 2;
        let comparison = match instruction.source() {
            LESS => Comparison::Less,
            GREATER => Comparison::Greater,
            EQUAL => Comparison::Equal,
            _ => return None,
        };
        match instruction.target() & !Self::HINT {
            Self::ALWAYS => Some(Self::Always),
            Self::IF => Some(Self::Is(comparison)),
            Self::IF_NOT => Some(Self::IsNot(comparison)),
            _ => None,
        }
    }

    /// Whether the instruction acts after a comparison.
    pub(super) fn holds(self, result: Option<Comparison>) -> bool {
        match self {
            Self::Always => true,
            Self::Is(comparison) => result == Some(comparison),
            Self::IsNot(comparison) => result.is_some_and(|result| result != comparison),
        }
    }
}

impl From<Ordering> for Comparison {
    fn from(ordering: Ordering) -> Self {
        match ordering {
            Ordering::Less => Self::Less,
            Ordering::Greater => Self::Greater,
            Ordering::Equal => Self::Equal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_condition_needs_a_comparison() {
        assert!(When::Always.holds(None));
        assert!(!When::IsNot(Comparison::Less).holds(None));
        assert!(When::IsNot(Comparison::Less).holds(Some(Comparison::Equal)));
        assert!(!When::Is(Comparison::Equal).holds(Some(Comparison::Greater)));
    }
}
