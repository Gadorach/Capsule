/// What an instruction of the console's processor does, as far as the import needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Operation {
    /// Adds a number to a register.
    Add,
    /// Adds a number shifted by 16 bits to a register.
    AddHigh,
    /// Adds two registers.
    AddRegisters,
    /// Copies the target register to the source register.
    Copy,
    /// Moves the bits of the target register up and keeps the ones of a mask, in the source register.
    ShiftUp { distance: u32, mask: u32 },
    /// Extends the sign of the byte of the target register, in the source register.
    ExtendByte,
    /// Reads a word.
    Load,
    /// Reads a word at the sum of two registers.
    LoadIndexed,
    /// Reads a byte.
    LoadByte,
    /// Reads a signed halfword.
    LoadHalf,
    /// Writes a word.
    Store,
    /// Calls the function at a distance from the instruction.
    Call(i32),
    /// Goes on at a distance from the instruction.
    Jump(i32),
    /// Goes on at a distance from the instruction, on a condition.
    JumpIf(i32),
    /// Ends the function, on a condition.
    Return,
    /// Goes on where the counter tells, on a condition.
    JumpToCounter,
    /// Writes the target register in the counter.
    WriteCounter,
    /// Compares the source register to a number.
    Compare,
    /// Compares the source register to a number, both without a sign.
    CompareUnsigned,
    /// Compares something else.
    OtherComparison,
    /// Changes the target register.
    OtherWithTarget,
    /// Changes the source register.
    OtherWithSource,
    /// Changes no register that matters.
    Other,
}

/// An instruction of the console's processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Instruction(pub(super) u32);

impl Instruction {
    const OPERATION_SHIFT: u32 = 26;
    const REGISTER_MASK: u32 = 0x1f;
    const TARGET_SHIFT: u32 = 21;
    const SOURCE_SHIFT: u32 = 16;
    const SECOND_SOURCE_SHIFT: u32 = 11;
    const LOW_HALF: u32 = 0xffff;
    const EXTENDED_SHIFT: u32 = 1;
    const EXTENDED_MASK: u32 = 0x3ff;
    const CALLS: u32 = 1;
    const DISTANCE_MASK: u32 = 0x03ff_fffc;
    /// Bits above the distance of a jump, dropped to extend its sign.
    const DISTANCE_SPARE_BITS: u32 = 6;
    /// Bits of a conditional jump that are not its distance.
    const SHORT_DISTANCE_MASK: i32 = !3;
    const FIRST_BIT_SHIFT: u32 = 6;

    const MULTIPLY: u32 = 7;
    const SUBTRACT: u32 = 8;
    const ADD_CARRYING: u32 = 12;
    const ADD_CARRYING_RECORDING: u32 = 13;
    const ADD: u32 = 14;
    const ADD_HIGH: u32 = 15;
    const COMPARE_UNSIGNED: u32 = 10;
    const COMPARE: u32 = 11;
    const JUMP_IF: u32 = 16;
    const JUMP: u32 = 18;
    const JUMP_TO_REGISTER: u32 = 19;
    const ROTATE_INSERT: u32 = 20;
    const ROTATE: u32 = 21;
    const OR: u32 = 24;
    const OR_HIGH: u32 = 25;
    const EXCLUSIVE_OR: u32 = 26;
    const EXCLUSIVE_OR_HIGH: u32 = 27;
    const AND: u32 = 28;
    const AND_HIGH: u32 = 29;
    const EXTENDED: u32 = 31;
    const LOAD_WORD: u32 = 32;
    const LOAD_BYTE: u32 = 34;
    const LOAD_BYTE_UPDATING: u32 = 35;
    const STORE_WORD: u32 = 36;
    const LOAD_HALF: u32 = 40;
    const LOAD_SIGNED_HALF: u32 = 42;

    const EXTENDED_COMPARE: u32 = 0;
    const EXTENDED_COMPARE_UNSIGNED: u32 = 32;
    const EXTENDED_LOAD_WORD: u32 = 23;
    const EXTENDED_ADD: u32 = 266;
    const EXTENDED_OR: u32 = 444;
    const EXTENDED_WRITE_SPECIAL: u32 = 467;
    const EXTENDED_BYTE: u32 = 954;
    const EXTENDED_RETURN: u32 = 16;
    const EXTENDED_JUMP_TO_COUNTER: u32 = 528;
    /// Special register the jumps can go to, its two halves being swapped.
    const COUNTER: u32 = 0x120;

    /// The register an instruction usually writes.
    pub(super) const fn target(self) -> u32 {
        (self.0 >> Self::TARGET_SHIFT) & Self::REGISTER_MASK
    }

    /// The register an instruction usually reads.
    pub(super) const fn source(self) -> u32 {
        (self.0 >> Self::SOURCE_SHIFT) & Self::REGISTER_MASK
    }

    /// The number written in the instruction.
    pub(super) const fn signed_immediate(self) -> i32 {
        (self.0 & Self::LOW_HALF) as u16 as i16 as i32
    }

    /// The same number, without a sign.
    pub(super) const fn unsigned_immediate(self) -> u32 {
        self.0 & Self::LOW_HALF
    }

    /// The other register an instruction reads.
    pub(super) const fn second_source(self) -> u32 {
        (self.0 >> Self::SECOND_SOURCE_SHIFT) & Self::REGISTER_MASK
    }

    const fn extended(self) -> u32 {
        (self.0 >> Self::EXTENDED_SHIFT) & Self::EXTENDED_MASK
    }

    const fn special_register(self) -> u32 {
        (self.0 >> Self::SECOND_SOURCE_SHIFT) & Self::EXTENDED_MASK
    }

    const fn distance(self) -> i32 {
        ((self.0 & Self::DISTANCE_MASK) << Self::DISTANCE_SPARE_BITS) as i32 >> Self::DISTANCE_SPARE_BITS
    }

    /// Moves the bits up, then keeps the ones between two places counted from the highest.
    const fn shift_up(self) -> Operation {
        let first = (self.0 >> Self::FIRST_BIT_SHIFT) & Self::REGISTER_MASK;
        let last = (self.0 >> Self::EXTENDED_SHIFT) & Self::REGISTER_MASK;
        let from_first = u32::MAX >> first;
        let to_last = u32::MAX << (u32::BITS - 1 - last);
        if first > last {
            return Operation::OtherWithSource;
        }
        Operation::ShiftUp {
            distance: self.second_source(),
            mask: from_first & to_last,
        }
    }

    /// What the instruction does.
    pub(super) const fn operation(self) -> Operation {
        match self.0 >> Self::OPERATION_SHIFT {
            Self::ADD => Operation::Add,
            Self::ADD_HIGH => Operation::AddHigh,
            Self::LOAD_WORD => Operation::Load,
            Self::LOAD_BYTE => Operation::LoadByte,
            Self::LOAD_SIGNED_HALF => Operation::LoadHalf,
            Self::STORE_WORD => Operation::Store,
            Self::JUMP if self.0 & Self::CALLS != 0 => Operation::Call(self.distance()),
            Self::JUMP => Operation::Jump(self.distance()),
            Self::JUMP_IF => Operation::JumpIf(self.signed_immediate() & Self::SHORT_DISTANCE_MASK),
            Self::COMPARE => Operation::Compare,
            Self::COMPARE_UNSIGNED => Operation::CompareUnsigned,
            Self::JUMP_TO_REGISTER if self.0 & Self::CALLS == 0 => match self.extended() {
                Self::EXTENDED_RETURN => Operation::Return,
                Self::EXTENDED_JUMP_TO_COUNTER => Operation::JumpToCounter,
                _ => Operation::Other,
            },
            Self::EXTENDED => match self.extended() {
                Self::EXTENDED_OR if self.second_source() == self.target() => Operation::Copy,
                Self::EXTENDED_OR => Operation::OtherWithSource,
                Self::EXTENDED_BYTE => Operation::ExtendByte,
                Self::EXTENDED_ADD => Operation::AddRegisters,
                Self::EXTENDED_LOAD_WORD => Operation::LoadIndexed,
                Self::EXTENDED_COMPARE | Self::EXTENDED_COMPARE_UNSIGNED => Operation::OtherComparison,
                Self::EXTENDED_WRITE_SPECIAL if self.special_register() == Self::COUNTER => {
                    Operation::WriteCounter
                }
                Self::EXTENDED_WRITE_SPECIAL => Operation::Other,
                _ => Operation::OtherWithTarget,
            },
            Self::MULTIPLY
            | Self::SUBTRACT
            | Self::ADD_CARRYING
            | Self::ADD_CARRYING_RECORDING
            | Self::LOAD_BYTE_UPDATING
            | Self::LOAD_HALF => Operation::OtherWithTarget,
            Self::OR if self.0 & Self::LOW_HALF == 0 => Operation::Copy,
            Self::ROTATE => self.shift_up(),
            Self::ROTATE_INSERT
            | Self::OR
            | Self::OR_HIGH
            | Self::EXCLUSIVE_OR
            | Self::EXCLUSIVE_OR_HIGH
            | Self::AND
            | Self::AND_HIGH => Operation::OtherWithSource,
            _ => Operation::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instructions_are_recognised() {
        let known = [
            (0x3c80_802d, Operation::AddHigh),
            (0x3884_3380, Operation::Add),
            (0x7c7f_1b78, Operation::Copy),
            (0x909f_04b0, Operation::Store),
            (0x4bff_fff1, Operation::Call(-16)),
            (0x4800_0008, Operation::Jump(8)),
            (0x4e80_0020, Operation::Return),
            (0x4082_0014, Operation::JumpIf(20)),
            (0x2c00_0618, Operation::Compare),
            (0x2800_000e, Operation::CompareUnsigned),
            (0x4d81_0020, Operation::Return),
            (0x7c09_03a6, Operation::WriteCounter),
            (0x7c08_03a6, Operation::Other),
            (0x4e80_0420, Operation::JumpToCounter),
            (0x4e80_0421, Operation::Other),
            (0x7c00_0774, Operation::ExtendByte),
            (0x7c84_002e, Operation::LoadIndexed),
            (
                0x5400_103a,
                Operation::ShiftUp {
                    distance: 2,
                    mask: 0xffff_fffc,
                },
            ),
        ];
        for (code, operation) in known {
            assert_eq!(Instruction(code).operation(), operation, "{code:#x}");
        }
        assert_eq!(Instruction(0x3884_ff80).signed_immediate(), -128);
        assert_eq!(Instruction(0x2800_ff80).unsigned_immediate(), 0xff80);
    }
}
