use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::borg_kind::BorgKind;
use super::condition::{Comparison, When};
use super::instruction::{Instruction, Operation};

/// Fields of a unit that hold the tables of its borg.
pub(super) const STATISTICS_FIELD: i32 = 0x4ac;
pub(super) const FAMILY_FIELD: i32 = 0x4b0;
pub(super) const ACTIONS_FIELD: i32 = 0x4f0;
pub(super) const STRIKES_FIELD: i32 = 0x27c;
pub(super) const SCRIPTS_FIELD: i32 = 0x1d80;
pub(super) const REACTION_SCRIPTS_FIELD: i32 = 0x1d84;
pub(super) const DESCRIPTORS_FIELD: i32 = 0x1d88;
pub(super) const REACTION_DESCRIPTORS_FIELD: i32 = 0x1d8c;
pub(super) const CUES_FIELD: i32 = 0x4e8;
/// Field that holds the function that starts a borg.
pub(super) const START_FIELD: i32 = 0x4b8;
/// Fields of a unit that tell which borg it is, the variant being the second byte of the borg.
const SLOT_FIELD: i32 = 0x3e7;
/// Field that tells what a unit is there for, 0 being the usual one.
const PURPOSE_FIELD: i32 = 0x48a;
const BORG_FIELD: i32 = 0x3e8;
const VARIANT_FIELD: i32 = 0x3e9;

/// Most instructions followed in a function.
const LONGEST_FUNCTION: u32 = 4000;
/// Functions called by the ones that are called are followed too, no further.
const DEEPEST_CALL: u32 = 2;
const INSTRUCTION_SIZE: u32 = 4;
const STACK_REGISTER: u32 = 1;
const FIRST_ARGUMENT: u32 = 3;
const SECOND_ARGUMENT: u32 = 4;
const LAST_ARGUMENT: u32 = 10;
/// Registers a call may change.
const LAST_VOLATILE: u32 = 12;

/// What is known of a value while the function is followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Value {
    Number(u32),
    /// Place in the unit.
    Unit(i32),
    /// Place in the stack.
    Stack(i32),
    /// Place in the numbers of the file of the borg.
    Statistics(i32),
}

impl Value {
    const fn plus(self, distance: i32) -> Self {
        match self {
            Self::Number(number) => Self::Number(number.wrapping_add_signed(distance)),
            Self::Unit(place) => Self::Unit(place.wrapping_add(distance)),
            Self::Stack(place) => Self::Stack(place.wrapping_add(distance)),
            Self::Statistics(place) => Self::Statistics(place.wrapping_add(distance)),
        }
    }

    const fn sum(self, other: Self) -> Option<Self> {
        match (self, other) {
            (value, Self::Number(number)) | (Self::Number(number), value) => {
                Some(value.plus(number.cast_signed()))
            }
            _ => None,
        }
    }

    const fn number(self) -> Option<u32> {
        match self {
            Self::Number(number) => Some(number),
            _ => None,
        }
    }
}

/// What the function that prepares a borg writes in the unit.
///
/// The function gives each unit the addresses of the tables of its borg.
/// Borgs that share it can have tables of their own.
#[derive(Debug, Clone)]
pub(super) struct BorgSetup {
    kind: BorgKind,
    fields: BTreeMap<i32, Value>,
    /// Function whose calls are noted.
    noted: Option<Address>,
    /// Second argument of each noted call.
    second_arguments: Vec<u32>,
}

/// What a function has worked out so far.
struct Work {
    registers: BTreeMap<u32, Value>,
    stack: BTreeMap<i32, Value>,
    /// Result of the last comparison, when both numbers were known.
    comparison: Option<Comparison>,
    /// Where the jumps to the counter go.
    counter: Option<Value>,
}

impl Work {
    fn register(&self, register: u32) -> Option<Value> {
        self.registers.get(&register).copied()
    }

    /// The first register an instruction reads, the register 0 being the number 0.
    fn base(&self, instruction: Instruction) -> Option<Value> {
        match instruction.source() {
            0 => Some(Value::Number(0)),
            register => self.register(register),
        }
    }

    /// The place an instruction reads or writes.
    fn near(&self, instruction: Instruction) -> Option<Value> {
        let base = self.base(instruction)?;
        Some(base.plus(instruction.signed_immediate()))
    }

    fn set(&mut self, register: u32, value: Option<Value>) {
        match value {
            Some(value) => self.registers.insert(register, value),
            None => self.registers.remove(&register),
        };
    }

    fn compare(&mut self, instruction: Instruction) {
        let number = self.register(instruction.source()).and_then(Value::number);
        let ordering = number.map(|number| number.cast_signed().cmp(&instruction.signed_immediate()));
        self.comparison = ordering.map(Comparison::from);
    }

    fn compare_unsigned(&mut self, instruction: Instruction) {
        let number = self.register(instruction.source()).and_then(Value::number);
        let ordering = number.map(|number| number.cmp(&instruction.unsigned_immediate()));
        self.comparison = ordering.map(Comparison::from);
    }

    /// Whether an instruction acts, one whose condition is not known never doing it.
    fn holds(&self, instruction: Instruction) -> bool {
        When::of(instruction).is_some_and(|when| when.holds(self.comparison))
    }
}

impl BorgSetup {
    /// Follows the function that prepares a borg.
    pub(super) fn read(
        executable: &DolExecutable,
        function: Address,
        kind: BorgKind,
    ) -> Result<Self, DolExecutableError> {
        let mut setup = Self::new(kind, None);
        setup.follow_from_unit(executable, function)?;
        Ok(setup)
    }

    /// The numbers the function that starts the borg gives to another one, besides the unit.
    pub(super) fn second_arguments(
        &self,
        executable: &DolExecutable,
        called: Address,
    ) -> Result<Vec<u32>, DolExecutableError> {
        let mut start = Self::new(self.kind, Some(called));
        if let Some(function) = self.table(START_FIELD) {
            start.follow_from_unit(executable, function)?;
        }
        Ok(start.second_arguments)
    }

    const fn new(kind: BorgKind, noted: Option<Address>) -> Self {
        Self {
            kind,
            fields: BTreeMap::new(),
            noted,
            second_arguments: Vec::new(),
        }
    }

    fn follow_from_unit(
        &mut self,
        executable: &DolExecutable,
        function: Address,
    ) -> Result<(), DolExecutableError> {
        let registers = BTreeMap::from([(FIRST_ARGUMENT, Value::Unit(0))]);
        self.follow(executable, function, registers, 0)
    }

    /// The table whose address is in a field of the unit.
    pub(super) fn table(&self, field: i32) -> Option<Address> {
        match self.fields.get(&field)? {
            Value::Number(address) if *address != 0 => Some(Address(*address)),
            _ => None,
        }
    }

    /// Where the numbers of the borg start in its file, which can hold the ones of several borgs.
    pub(super) fn statistics(&self) -> Option<usize> {
        match self.fields.get(&STATISTICS_FIELD)? {
            Value::Statistics(place) => usize::try_from(*place).ok(),
            _ => None,
        }
    }

    fn follow(
        &mut self,
        executable: &DolExecutable,
        function: Address,
        mut registers: BTreeMap<u32, Value>,
        depth: u32,
    ) -> Result<(), DolExecutableError> {
        registers.insert(STACK_REGISTER, Value::Stack(0));
        let mut work = Work {
            registers,
            stack: BTreeMap::new(),
            comparison: None,
            counter: None,
        };
        let mut place = function;
        for _ in 0..LONGEST_FUNCTION {
            let instruction = Instruction(executable.u32(place)?);
            let distant = |distance| Address(place.0.wrapping_add_signed(distance));
            let mut next = place.offset(INSTRUCTION_SIZE);
            match instruction.operation() {
                Operation::Call(distance) => {
                    if self.noted == Some(distant(distance)) {
                        let number = work.register(SECOND_ARGUMENT).and_then(Value::number);
                        self.second_arguments.extend(number);
                    } else if depth < DEEPEST_CALL {
                        let arguments = work.registers.range(FIRST_ARGUMENT..=LAST_ARGUMENT);
                        let arguments = arguments.map(|(register, value)| (*register, *value)).collect();
                        self.follow(executable, distant(distance), arguments, depth + 1)?;
                    }
                    let is_volatile = |register: &u32| (FIRST_ARGUMENT..=LAST_VOLATILE).contains(register);
                    work.registers.retain(|register, _| !is_volatile(register));
                }
                Operation::Jump(distance) => next = distant(distance),
                Operation::JumpIf(distance) if work.holds(instruction) => next = distant(distance),
                Operation::Return if work.holds(instruction) => break,
                Operation::JumpToCounter if work.holds(instruction) => {
                    let Some(address) = work.counter.and_then(Value::number) else {
                        break;
                    };
                    next = Address(address);
                }
                operation => self.work(executable, &mut work, instruction, operation),
            }
            place = next;
        }
        Ok(())
    }

    /// Follows an instruction that only changes registers and memory.
    fn work(
        &mut self,
        executable: &DolExecutable,
        work: &mut Work,
        instruction: Instruction,
        operation: Operation,
    ) {
        let (target, source) = (instruction.target(), instruction.source());
        let near = work.near(instruction);
        match operation {
            Operation::AddHigh => {
                let high = instruction.signed_immediate() << u16::BITS;
                let base = work.base(instruction);
                work.set(target, base.map(|base| base.plus(high)));
            }
            Operation::Add => work.set(target, near),
            Operation::AddRegisters => work.set(target, sum(work, instruction)),
            Operation::Copy => work.set(source, work.register(target)),
            Operation::ShiftUp { distance, mask } => {
                let number = work.register(target).and_then(Value::number);
                let shifted = number.map(|number| Value::Number(number.rotate_left(distance) & mask));
                work.set(source, shifted);
            }
            Operation::ExtendByte => {
                let number = work.register(target).and_then(Value::number);
                let extended = number.map(|number| Value::Number(i32::from(number as i8).cast_unsigned()));
                work.set(source, extended);
            }
            Operation::Load => work.set(target, self.word(executable, work, near)),
            Operation::LoadIndexed => {
                let place = sum(work, instruction);
                work.set(target, self.word(executable, work, place));
            }
            Operation::LoadByte => work.set(target, self.byte(executable, near)),
            Operation::LoadHalf => {
                let is_borg = near == Some(Value::Unit(BORG_FIELD));
                let borg = self.kind.number();
                work.set(target, is_borg.then_some(Value::Number(borg)));
            }
            Operation::Store => {
                let value = work.register(target);
                match near {
                    Some(Value::Unit(field)) => write(&mut self.fields, field, value),
                    Some(Value::Stack(slot)) => write(&mut work.stack, slot, value),
                    _ => {}
                }
            }
            Operation::Compare => work.compare(instruction),
            Operation::CompareUnsigned => work.compare_unsigned(instruction),
            Operation::WriteCounter => work.counter = work.register(target),
            Operation::OtherComparison => work.comparison = None,
            Operation::OtherWithTarget => work.set(target, None),
            Operation::OtherWithSource => work.set(source, None),
            Operation::Call(_)
            | Operation::Jump(_)
            | Operation::JumpIf(_)
            | Operation::Return
            | Operation::JumpToCounter
            | Operation::Other => {}
        }
    }

    fn word(&self, executable: &DolExecutable, work: &Work, place: Option<Value>) -> Option<Value> {
        match place? {
            // The memory the game fills holds the addresses of the files.
            Value::Number(address) => Some(
                executable
                    .u32(Address(address))
                    .map_or(Value::Statistics(0), Value::Number),
            ),
            Value::Unit(field) => self.fields.get(&field).copied(),
            Value::Stack(slot) => work.stack.get(&slot).copied(),
            Value::Statistics(_) => None,
        }
    }

    fn byte(&self, executable: &DolExecutable, place: Option<Value>) -> Option<Value> {
        let number = match place? {
            Value::Number(address) => executable.u8(Address(address)).ok()?.into(),
            // Every slot has the same tables.
            Value::Unit(SLOT_FIELD | PURPOSE_FIELD) => 0,
            Value::Unit(BORG_FIELD) => self.kind.family,
            Value::Unit(VARIANT_FIELD) => self.kind.variant,
            _ => return None,
        };
        Some(Value::Number(number))
    }
}

fn sum(work: &Work, instruction: Instruction) -> Option<Value> {
    work.base(instruction)?
        .sum(work.register(instruction.second_source())?)
}

fn write(memory: &mut BTreeMap<i32, Value>, place: i32, value: Option<Value>) {
    match value {
        Some(value) => memory.insert(place, value),
        None => memory.remove(&place),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETUP: Address = Address(0x8000_1000);
    const START: Address = Address(0x8000_1040);
    const JET: Address = Address(0x8000_1050);

    fn executable() -> DolExecutable {
        let setup = [
            0xa803_03e8_u32, // The borg.
            0x2c00_050c,     // Is it 0x50c?
            0x3c80_802d,
            0x3884_0100,
            0x4082_0008, // Skips the next instruction when it is not.
            0x3884_0080,
            0x9083_04b0, // Its family.
            0x3ca0_8043,
            0x80a5_5378, // The file of the borg, in memory the game fills.
            0x38a5_01b0,
            0x90a3_04ac, // Its numbers.
            0x3cc0_8000,
            0x38c6_1040,
            0x90c3_04b8, // The function that starts it.
            0x4e80_0020,
            0,
        ];
        let start = [0x3880_0007, 0x4800_000d, 0x4e80_0020, 0, 0x4e80_0020];
        let words = setup.into_iter().chain(start);
        let data = words.flat_map(u32::to_be_bytes).collect();
        DolExecutable::new([(SETUP, data)])
    }

    fn setup(variant: u32) -> BorgSetup {
        let kind = BorgKind { family: 5, variant };
        BorgSetup::read(&executable(), SETUP, kind).expect("a function that can be followed")
    }

    #[test]
    fn borgs_that_share_a_function_have_tables_of_their_own() {
        assert_eq!(setup(0).table(FAMILY_FIELD), Some(Address(0x802d_0100)));
        assert_eq!(setup(0x0c).table(FAMILY_FIELD), Some(Address(0x802d_0180)));
        assert_eq!(setup(0).table(STRIKES_FIELD), None);
    }

    #[test]
    fn a_list_of_cases_leads_to_the_tables_of_each_borg() {
        const FIRST_CASE: u32 = 0x8000_1030;
        let function = [
            0xa883_03e8_u32, // The borg.
            0x3ca0_802d,
            0x90a3_04b0, // The family of most of them.
            0x3804_faf9, // Cases from 0x507.
            0x2800_0001,
            0x4d81_0020, // Leaves unless there is one.
            0x5400_103a,
            0x3c80_8000,
            0x3884_1040,
            0x7c04_002e,
            0x7c09_03a6,
            0x4e80_0420,
            0x4e80_0020, // The case of 0x507.
            0x38a5_0080, // The one of 0x508.
            0x90a3_04b0,
            0x4e80_0020,
            FIRST_CASE,
            FIRST_CASE + 4,
        ];
        let data = function.into_iter().flat_map(u32::to_be_bytes).collect();
        let executable = DolExecutable::new([(SETUP, data)]);
        let family = |variant| {
            let kind = BorgKind { family: 5, variant };
            let setup = BorgSetup::read(&executable, SETUP, kind);
            setup
                .expect("a function that can be followed")
                .table(FAMILY_FIELD)
        };
        let usual = Some(Address(0x802d_0000));
        assert_eq!([3, 7, 9].map(family), [usual; 3]);
        assert_eq!(family(8), Some(Address(0x802d_0080)));
    }

    #[test]
    fn the_numbers_of_a_form_are_further_in_the_file() {
        assert_eq!(setup(0).statistics(), Some(0x1b0));
    }

    #[test]
    fn what_a_borg_starts_is_known_by_the_calls() {
        let setup = setup(0);
        assert_eq!(setup.table(START_FIELD), Some(START));
        let given = setup.second_arguments(&executable(), JET);
        assert_eq!(given.expect("a function that can be followed"), [7]);
    }
}
