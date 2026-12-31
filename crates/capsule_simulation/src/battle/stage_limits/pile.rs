use super::KeptBodies;

/// Size of a borg that nothing has made smaller.
const WHOLE: f32 = 1.0;

/// Units that a ceiling presses against the floor, one on the other.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Pile {
    /// The units, from the one the ceiling touches to the one on the floor.
    pub(super) units: Vec<usize>,
    /// How much shorter all of them have to be.
    pub(super) excess: f32,
}

impl Pile {
    /// Most units that the floor under the lowest one makes shorter.
    const MOST: usize = 3;

    /// The units between the ceiling that a unit touches and the floor, unless they do not touch the floor.
    pub(super) fn under(bodies: &KeptBodies, unit: usize) -> Option<Self> {
        let bodies = &bodies.0;
        let body = &bodies[unit];
        if body.rise > 0.0 {
            return Some(Self {
                units: vec![unit],
                excess: body.rise.max(body.press),
            });
        }
        let units = std::iter::successors(Some(unit), |&unit| bodies[unit].carrier);
        let mut pile = Vec::with_capacity(Self::MOST);
        for unit in units.take(Self::MOST) {
            pile.push(unit);
            let rise = bodies[unit].rise;
            if rise > 0.0 {
                return Some(Self {
                    units: pile,
                    excess: rise,
                });
            }
        }
        None
    }

    /// What each of its units becomes shorter by, `sizes` and `rooms` being their sizes and the heights they have to
    /// themselves: the share of its height that it keeps.
    ///
    /// Those that something has already made smaller stay as they are, unless all are.
    pub(super) fn shares(&self, sizes: &[f32], rooms: &[f32]) -> Vec<f32> {
        let is_whole = |size: f32| size >= WHOLE;
        let whole = sizes.iter().filter(|&&size| is_whole(size)).count();
        let part = self.excess / if whole == 0 { sizes.len() } else { whole } as f32;
        let units = sizes.iter().zip(rooms);
        units
            .map(|(&size, &room)| {
                let shrinks = whole == 0 || is_whole(size);
                if shrinks && room > 0.0 {
                    room / (room + part)
                } else {
                    WHOLE
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::KeptBody;
    use super::*;

    /// Units that stand one on the other, `rises` telling how far the floor has raised each one.
    fn bodies<const COUNT: usize>(rises: [f32; COUNT]) -> KeptBodies {
        let bodies = rises.into_iter().enumerate();
        KeptBodies(
            bodies
                .map(|(unit, rise)| KeptBody {
                    carrier: (unit + 1 < COUNT).then_some(unit + 1),
                    rise,
                    press: 4.0,
                    ..KeptBody::default()
                })
                .collect(),
        )
    }

    fn pile(units: &[usize], excess: f32) -> Option<Pile> {
        Some(Pile {
            units: units.to_vec(),
            excess,
        })
    }

    #[test]
    fn a_unit_on_the_floor_bears_the_ceiling_alone() {
        assert_eq!(Pile::under(&bodies([3.0]), 0), pile(&[0], 4.0));
        assert_eq!(Pile::under(&bodies([6.0, 5.0]), 0), pile(&[0], 6.0));
        assert_eq!(Pile::under(&bodies([0.0]), 0), None);
    }

    #[test]
    fn a_pile_goes_down_to_the_first_unit_the_floor_raises() {
        assert_eq!(Pile::under(&bodies([0.0, 5.0]), 0), pile(&[0, 1], 5.0));
        assert_eq!(Pile::under(&bodies([0.0, 0.0, 5.0]), 0), pile(&[0, 1, 2], 5.0));
        assert_eq!(Pile::under(&bodies([0.0, 0.0, 0.0, 5.0]), 0), None);
    }

    #[test]
    fn the_whole_units_of_a_pile_share_what_is_missing() {
        let pile = pile(&[0, 1], 20.0).expect("a pile");
        assert_eq!(pile.shares(&[1.0, 1.0], &[90.0, 40.0]), [0.9, 0.8]);
        assert_eq!(pile.shares(&[0.5, 1.0], &[90.0, 80.0]), [1.0, 0.8]);
        assert_eq!(pile.shares(&[0.5, 0.5], &[90.0, 40.0]), [0.9, 0.8]);
        assert_eq!(pile.shares(&[1.0, 1.0], &[0.0, 40.0]), [1.0, 0.8]);
    }
}
