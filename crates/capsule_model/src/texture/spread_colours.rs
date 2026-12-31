/// The pixels around one, those that touch its sides first.
const AROUND: [[isize; 2]; 8] = [
    [-1, 0],
    [1, 0],
    [0, -1],
    [0, 1],
    [-1, -1],
    [1, -1],
    [-1, 1],
    [1, 1],
];

/// Gives the pixels that are not seen the colours of those that are, as far as `reach` pixels from them.
///
/// What mixes the pixels of a picture then finds no other colour at the edges of its holes.
#[must_use]
pub fn spread_colours(
    mut colours: Vec<[f32; 3]>,
    mut seen: Vec<bool>,
    [width, height]: [usize; 2],
    reach: usize,
) -> Vec<[f32; 3]> {
    let next_to = |position: usize| {
        let (left, top) = (position % width, position / width);
        AROUND.into_iter().filter_map(move |[across, down]| {
            let left = left.checked_add_signed(across).filter(|left| *left < width)?;
            let top = top.checked_add_signed(down).filter(|top| *top < height)?;
            Some(top * width + left)
        })
    };
    let mut hidden: Vec<usize> = (0..seen.len()).filter(|position| !seen[*position]).collect();
    for _ in 0..reach {
        let mut reached = Vec::new();
        hidden.retain(|&position| {
            let near: Vec<_> = next_to(position).filter(|near| seen[*near]).collect();
            if near.is_empty() {
                return true;
            }
            let sum = |channel: usize| near.iter().map(|near| colours[*near][channel]).sum::<f32>();
            reached.push((
                position,
                [0, 1, 2].map(|channel| sum(channel) / near.len() as f32),
            ));
            false
        });
        if reached.is_empty() {
            break;
        }
        for (position, colour) in reached {
            colours[position] = colour;
            seen[position] = true;
        }
    }
    colours
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colours_go_as_far_as_they_are_told() {
        let colours = vec![[1.0, 0.0, 0.5], [0.0; 3], [0.0; 3], [0.0; 3]];
        let seen = vec![true, false, false, false];
        let spread = spread_colours(colours, seen, [4, 1], 2);
        assert_eq!(
            spread,
            [[1.0, 0.0, 0.5], [1.0, 0.0, 0.5], [1.0, 0.0, 0.5], [0.0; 3]]
        );
    }

    #[test]
    fn a_pixel_between_two_colours_is_their_mean() {
        let colours = vec![[1.0; 3], [0.0; 3], [0.5; 3]];
        let spread = spread_colours(colours, vec![true, false, true], [3, 1], 1);
        assert_eq!(spread[1], [0.75; 3]);
    }
}
