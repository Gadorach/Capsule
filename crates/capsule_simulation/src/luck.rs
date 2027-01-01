use fastrand::Rng;
use rhai::INT;

/// `Rng::usize` and `Rng::choice` use different bits on 32-bit targets.
/// The simulation follows the existing 64-bit desktop draws on every CPU.
pub(crate) trait Draw {
    fn index(&mut self, count: usize) -> usize;
    fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T>;
}

impl Draw for Rng {
    fn index(&mut self, count: usize) -> usize {
        self.u64(0..count as u64) as usize
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        (!items.is_empty()).then(|| &items[self.index(items.len())])
    }
}

/// Where the numbers something draws by chance come from: the same seed gives the same ones in the same order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Luck(Rng);

impl Luck {
    /// The luck that starts from a seed.
    pub(crate) fn with_seed(seed: u64) -> Self {
        Self(Rng::with_seed(seed))
    }

    /// A number from 0 to 1, without 1.
    pub(crate) fn fraction(&mut self) -> f32 {
        self.0.f32()
    }

    /// A whole number from 0 to the one before `count`.
    pub(crate) fn number(&mut self, count: INT) -> INT {
        self.0.i64(0..count.max(1))
    }

    /// What else can be drawn.
    pub(crate) fn source(&mut self) -> &mut Rng {
        &mut self.0
    }
}

impl Default for Luck {
    fn default() -> Self {
        Self::with_seed(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_match_desktop_and_empty_lists_do_not_draw() {
        let mut actual = Rng::with_seed(284_857_219);
        let mut desktop = actual.clone();
        let mut narrow = actual.clone();
        let mut different = false;
        for _ in 0..128 {
            assert_eq!(actual.pick::<u8>(&[]), None);
            for count in [1, 2, 3, 5, 20, 206] {
                let expected = desktop.u64(..count);
                assert_eq!(actual.index(count as usize) as u64, expected);
                different |= u64::from(narrow.u32(..count as u32)) != expected;
            }
        }
        assert_eq!(actual, desktop);
        assert!(different);
    }

    #[test]
    fn the_same_seed_gives_the_same_numbers_below_the_count() {
        let draw = |seed| {
            let mut luck = Luck::with_seed(seed);
            (0..32).map(|_| luck.number(4)).collect::<Vec<_>>()
        };
        assert_eq!(draw(7), draw(7));
        assert_ne!(draw(7), draw(8));
        assert!(draw(7).iter().all(|number| (0..4).contains(number)));
    }

    #[test]
    fn nothing_to_choose_from_gives_zero() {
        assert_eq!(Luck::default().number(0), 0);
    }
}
