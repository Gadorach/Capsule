use crate::import::condition::When;
use crate::import::instruction::{Instruction, Operation};

/// What an instruction does in a function that chooses the numbers of a borg.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ChoiceStep {
    /// Reads the number of the borg.
    ReadBorg,
    /// Compares the number of the borg.
    Compare(i32),
    /// Goes on at a distance from the instruction.
    Jump { when: When, distance: i32 },
    /// Ends the function.
    Return(When),
    /// Reads one of the small constants of the game, at a distance from their middle.
    Load { register: u32, distance: i32 },
    /// Writes a number in a field of the unit.
    Store { register: u32, field: i32 },
}

impl ChoiceStep {
    const OPERATION_SHIFT: u32 = 26;
    const COMPARE: u32 = 11;
    const JUMP_IF: u32 = 16;
    const RETURN: u32 = 19;
    const READ_BORG: u32 = 42;
    const LOAD: u32 = 48;
    const STORE: u32 = 52;

    /// Distance of a jump, whose lowest bits are something else.
    const DISTANCE_MASK: i32 = !3;

    /// Reads an instruction, or nothing when such a function has no use for it.
    pub(super) const fn read(code: u32) -> Option<Self> {
        let instruction = Instruction(code);
        let number = instruction.signed_immediate();
        let register = instruction.target();
        match code >> Self::OPERATION_SHIFT {
            Self::READ_BORG => Some(Self::ReadBorg),
            Self::COMPARE => Some(Self::Compare(number)),
            Self::LOAD => Some(Self::Load {
                register,
                distance: number,
            }),
            Self::STORE => Some(Self::Store {
                register,
                field: number,
            }),
            Self::JUMP_IF => match When::of(instruction) {
                Some(when) => Some(Self::Jump {
                    when,
                    distance: number & Self::DISTANCE_MASK,
                }),
                None => None,
            },
            Self::RETURN => match When::of(instruction) {
                Some(when) => Some(Self::Return(when)),
                None => None,
            },
            _ => match instruction.operation() {
                Operation::Jump(distance) => Some(Self::Jump {
                    when: When::Always,
                    distance,
                }),
                _ => None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::condition::Comparison;

    #[test]
    fn instructions_are_recognised() {
        let equal = When::Is(Comparison::Equal);
        let not_less = When::IsNot(Comparison::Less);
        let known = [
            (0xa803_03e8, ChoiceStep::ReadBorg),
            (0x2c00_0623, ChoiceStep::Compare(0x623)),
            (0x4d82_0020, ChoiceStep::Return(equal)),
            (
                0x4080_0238,
                ChoiceStep::Jump {
                    when: not_less,
                    distance: 0x238,
                },
            ),
            (
                0x4bff_fff0,
                ChoiceStep::Jump {
                    when: When::Always,
                    distance: -16,
                },
            ),
            (0x4e80_0020, ChoiceStep::Return(When::Always)),
            (
                0xc002_8908,
                ChoiceStep::Load {
                    register: 0,
                    distance: -0x76f8,
                },
            ),
            (
                0xd003_00b4,
                ChoiceStep::Store {
                    register: 0,
                    field: 0xb4,
                },
            ),
        ];
        for (code, step) in known {
            assert_eq!(ChoiceStep::read(code), Some(step), "{code:#x}");
        }
        assert_eq!(ChoiceStep::read(0x7c08_02a6), None);
    }
}
