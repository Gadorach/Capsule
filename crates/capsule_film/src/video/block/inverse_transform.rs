use crate::video::header::BLOCK_LENGTH;

/// Number of rows, and of columns, of a block.
pub(super) const SIDE: usize = 8;

/// A row or a column of numbers that are computed together.
type Lanes = [f32; SIDE];

/// Half of the cosines of the first quarter of a turn, in sixteenths of half a turn.
const COSINES: [f32; SIDE] = [
    0.5,
    0.490_392_64,
    0.461_939_77,
    0.415_734_8,
    0.353_553_4,
    0.277_785_12,
    0.191_341_72,
    0.097_545_16,
];
/// What each odd frequency gives to the first four pixels, the last four receiving the opposite.
const ODD: [[f32; SIDE / 2]; SIDE / 2] = [
    [COSINES[1], COSINES[3], COSINES[5], COSINES[7]],
    [COSINES[3], -COSINES[7], -COSINES[1], -COSINES[5]],
    [COSINES[5], -COSINES[1], COSINES[7], COSINES[3]],
    [COSINES[7], -COSINES[5], COSINES[3], -COSINES[1]],
];

/// The pixels the frequencies of a block add up to.
pub(super) fn inverse_transform(frequencies: &[i32; BLOCK_LENGTH]) -> [i32; BLOCK_LENGTH] {
    let mut rows = [[0.0; SIDE]; SIDE];
    for (row, frequencies) in rows.iter_mut().zip(frequencies.as_chunks::<SIDE>().0) {
        *row = frequencies.map(|frequency| frequency as f32);
    }
    let rows = transposed(&columns(&transposed(&columns(&rows))));
    let mut pixels = [0; BLOCK_LENGTH];
    for (pixels, row) in pixels.as_chunks_mut::<SIDE>().0.iter_mut().zip(&rows) {
        *pixels = row.map(|value| value.round_ties_even() as i32);
    }
    pixels
}

/// Transforms the eight columns at once.
fn columns(rows: &[Lanes; SIDE]) -> [Lanes; SIDE] {
    let sum = each(&rows[0], &rows[4], |first, middle| (first + middle) * COSINES[4]);
    let difference = each(&rows[0], &rows[4], |first, middle| (first - middle) * COSINES[4]);
    let wide = each(&rows[2], &rows[6], |low, high| {
        low * COSINES[2] + high * COSINES[6]
    });
    let narrow = each(&rows[2], &rows[6], |low, high| {
        low * COSINES[6] - high * COSINES[2]
    });
    let even = [
        each(&sum, &wide, |one, other| one + other),
        each(&difference, &narrow, |one, other| one + other),
        each(&difference, &narrow, |one, other| one - other),
        each(&sum, &wide, |one, other| one - other),
    ];
    let mut pixels = [[0.0; SIDE]; SIDE];
    for (index, (even, shares)) in even.iter().zip(ODD).enumerate() {
        let odd: Lanes = std::array::from_fn(|lane| {
            rows[1][lane] * shares[0]
                + rows[3][lane] * shares[1]
                + rows[5][lane] * shares[2]
                + rows[7][lane] * shares[3]
        });
        pixels[index] = each(even, &odd, |one, other| one + other);
        pixels[SIDE - 1 - index] = each(even, &odd, |one, other| one - other);
    }
    pixels
}

fn each(one: &Lanes, other: &Lanes, operation: impl Fn(f32, f32) -> f32) -> Lanes {
    std::array::from_fn(|lane| operation(one[lane], other[lane]))
}

fn transposed(rows: &[Lanes; SIDE]) -> [Lanes; SIDE] {
    std::array::from_fn(|column| rows.map(|row| row[column]))
}

#[cfg(test)]
mod tests {
    use std::f64::consts::{FRAC_1_SQRT_2, PI};

    use super::*;

    /// The transform as the standard writes it.
    fn exact(frequencies: &[i32; BLOCK_LENGTH]) -> [f64; BLOCK_LENGTH] {
        let wave = |place: usize, frequency: usize| {
            let share = if frequency == 0 { FRAC_1_SQRT_2 } else { 1.0 };
            share * ((2 * place + 1) as f64 * frequency as f64 * PI / 16.0).cos() / 2.0
        };
        std::array::from_fn(|pixel| {
            let values = frequencies.iter().enumerate();
            values
                .map(|(place, value)| {
                    f64::from(*value) * wave(pixel % 8, place % 8) * wave(pixel / 8, place / 8)
                })
                .sum()
        })
    }

    #[test]
    fn the_pixels_are_those_of_the_standard() {
        let mut number = 1_u32;
        for _ in 0..200 {
            let frequencies = std::array::from_fn(|_| {
                number = number.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (number >> 16) as i32 % 601 - 300
            });
            let pixels = inverse_transform(&frequencies);
            for (pixel, exact) in pixels.iter().zip(exact(&frequencies)) {
                assert!((f64::from(*pixel) - exact).abs() <= 0.501, "{pixel} {exact}");
            }
        }
    }
}
