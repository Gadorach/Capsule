use serde::Deserialize;

/// Pieces of a scene that one of its lights reaches alone, besides the one that comes from everywhere.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightShare {
    /// Position of the light among those that come from somewhere.
    pub light: usize,
    /// First and last piece of each group.
    pub pieces: Vec<[usize; 2]>,
}

impl LightShare {
    /// Position of the light that reaches a piece: the first one when no share has it.
    #[must_use]
    pub fn light_of(shares: &[Self], piece: usize) -> usize {
        let share = shares.iter().find(|share| {
            let mut groups = share.pieces.iter();
            groups.any(|&[first, last]| (first..=last).contains(&piece))
        });
        share.map_or(0, |share| share.light)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_without_a_share_gets_the_first_light() {
        let shares = [
            LightShare {
                light: 1,
                pieces: vec![[0, 1], [61, 80]],
            },
            LightShare {
                light: 2,
                pieces: vec![[104, 112]],
            },
        ];
        let lights = [0, 1, 2, 60, 61, 80, 81, 112].map(|piece| LightShare::light_of(&shares, piece));
        assert_eq!(lights, [1, 1, 0, 0, 1, 1, 0, 2]);
    }
}
