/// Numbers a sequence is known by.
pub(super) const SEED_LENGTH: usize = 17;
/// Numbers made at once.
const LENGTH: usize = 521;
/// Distance of the number each one is combined with.
const LAG: usize = 32;
/// Rounds before the first number that is used.
const FIRST_ROUNDS: usize = 4;
/// How far the two numbers that make a new one are moved, to the left then to the right.
const SEED_SHIFTS: (u32, u32) = (23, 9);
const NUMBER_SIZE: usize = size_of::<u32>();
/// Places of the four bytes of a number, the second one being further than it should.
const BYTE_SHIFTS: [u32; NUMBER_SIZE] = [24, 18, 8, 0];

/// Makes again the noise that fills the unused places of the discs.
#[derive(Debug, Clone)]
pub(super) struct JunkGenerator {
    numbers: [u32; LENGTH],
    /// Bytes already taken from the numbers.
    position: usize,
}

impl JunkGenerator {
    /// Starts a sequence.
    pub(super) fn new(seed: [u32; SEED_LENGTH]) -> Self {
        let mut numbers = [0; LENGTH];
        numbers[..SEED_LENGTH].copy_from_slice(&seed);
        for index in SEED_LENGTH..LENGTH {
            numbers[index] = (numbers[index - SEED_LENGTH] << SEED_SHIFTS.0)
                ^ (numbers[index - SEED_LENGTH + 1] >> SEED_SHIFTS.1)
                ^ numbers[index - 1];
        }
        let mut generator = Self { numbers, position: 0 };
        for _ in 0..FIRST_ROUNDS {
            generator.next_round();
        }
        generator
    }

    fn next_round(&mut self) {
        for index in 0..LENGTH {
            self.numbers[index] ^= self.numbers[(index + LENGTH - LAG) % LENGTH];
        }
    }
}

impl Iterator for JunkGenerator {
    type Item = u8;

    fn next(&mut self) -> Option<u8> {
        if self.position == LENGTH * NUMBER_SIZE {
            self.next_round();
            self.position = 0;
        }
        let number = self.numbers[self.position / NUMBER_SIZE];
        let shift = BYTE_SHIFTS[self.position % NUMBER_SIZE];
        self.position += 1;
        Some((number >> shift) as u8)
    }
}
