use super::motion_vector::MotionVector;
use crate::video::PictureError;
use crate::video::frame::{FilmFrame, Plane, Square};

/// Width of a macroblock, in pixels, and in the planes of the colours.
pub(super) const MACROBLOCK: usize = 16;
pub(super) const COLOUR_MACROBLOCK: usize = 8;

/// Copies a macroblock of another picture, or its average with what is already there.
pub(super) fn predict(
    source: &FilmFrame,
    target: &mut FilmFrame,
    macroblock: [usize; 2],
    vector: MotionVector,
    is_averaged: bool,
) -> Result<(), PictureError> {
    let colours = vector.for_colours();
    let square = |length| Square {
        corner: macroblock.map(|place| place * length),
        length,
    };
    let (whole, shared) = (square(MACROBLOCK), square(COLOUR_MACROBLOCK));
    copy(
        &source.brightness,
        &mut target.brightness,
        whole,
        vector,
        is_averaged,
    )?;
    copy(&source.blue, &mut target.blue, shared, colours, is_averaged)?;
    copy(&source.red, &mut target.red, shared, colours, is_averaged)
}

fn copy(
    source: &Plane,
    target: &mut Plane,
    square: Square,
    vector: MotionVector,
    is_averaged: bool,
) -> Result<(), PictureError> {
    let Square { corner, length } = square;
    let [left, top] = [(corner[0], vector.x), (corner[1], vector.y)].map(|(start, change)| {
        let place = i32::try_from(start).ok()? + change.div_euclid(2);
        usize::try_from(place).ok()
    });
    let (left, top) = left.zip(top).ok_or(PictureError::MissingReference)?;
    let [between_columns, between_rows] = [vector.x, vector.y].map(|change| change.rem_euclid(2) == 1);
    let [width, height] = [between_columns, between_rows].map(|is_between| length + usize::from(is_between));
    if left + width > source.width || top + height > source.height {
        return Err(PictureError::MissingReference);
    }
    for row in 0..length {
        let line = source.line([left, top + row], width);
        let mut values = [0; MACROBLOCK];
        let values = &mut values[..length];
        match (between_columns, between_rows) {
            (false, false) => values.copy_from_slice(line),
            (true, false) => {
                for (value, pair) in values.iter_mut().zip(line.windows(2)) {
                    *value = average([pair[0], pair[1]]);
                }
            }
            (false, true) => {
                let below = source.line([left, top + row + 1], width);
                for (value, (above, below)) in values.iter_mut().zip(line.iter().zip(below)) {
                    *value = average([*above, *below]);
                }
            }
            (true, true) => {
                let below = source.line([left, top + row + 1], width);
                let pairs = line.windows(2).zip(below.windows(2));
                for (value, (above, below)) in values.iter_mut().zip(pairs) {
                    *value = average([above[0], above[1], below[0], below[1]]);
                }
            }
        }
        let target = target.line_mut([corner[0], corner[1] + row], length);
        if is_averaged {
            for (target, value) in target.iter_mut().zip(values) {
                *target = average([*target, *value]);
            }
        } else {
            target.copy_from_slice(values);
        }
    }
    Ok(())
}

/// The average of some values, half of a step going up.
fn average<const COUNT: usize>(values: [u8; COUNT]) -> u8 {
    let mut sum = COUNT as u16 / 2;
    for value in values {
        sum += u16::from(value);
    }
    (sum / COUNT as u16) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slope() -> FilmFrame {
        let mut frame = FilmFrame::new([48, 32]);
        for plane in [&mut frame.brightness, &mut frame.blue, &mut frame.red] {
            let width = plane.width;
            for (index, value) in plane.values.iter_mut().enumerate() {
                *value = (index % width * 2 + index / width * 4) as u8;
            }
        }
        frame
    }

    #[test]
    fn a_vector_can_end_between_the_pixels() {
        let source = slope();
        let mut target = FilmFrame::new([48, 32]);
        let vector = MotionVector { x: -5, y: 3 };
        predict(&source, &mut target, [1, 0], vector, false).expect("a place in the picture");
        // Two and a half pixels to the left and one and a half down.
        assert_eq!(target.brightness.line([16, 0], 2), [33, 35]);
        // One pixel to the left, and a half of one down.
        assert_eq!(target.blue.line([8, 0], 2), [16, 18]);
        assert_eq!(target.brightness.line([15, 0], 1), [0]);
        predict(&source, &mut target, [1, 0], MotionVector::default(), true).expect("the same place");
        assert_eq!(target.brightness.line([16, 0], 2), [33, 35]);
        assert_eq!(target.red.line([8, 0], 2), [16, 18]);
    }

    #[test]
    fn nothing_comes_from_outside_the_picture() {
        let source = slope();
        let mut target = FilmFrame::new([48, 32]);
        for (macroblock, x, y) in [([0, 0], -1, 0), ([0, 0], 0, -2), ([2, 1], 1, 0), ([2, 1], 0, 1)] {
            let refusal = predict(&source, &mut target, macroblock, MotionVector { x, y }, false);
            assert_eq!(refusal, Err(PictureError::MissingReference));
        }
    }
}
