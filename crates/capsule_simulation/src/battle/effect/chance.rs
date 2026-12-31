use fastrand::Rng;

/// A number chance chooses between two limits.
pub(super) fn between([least, most]: [f32; 2], chance: &mut Rng) -> f32 {
    least + (most - least) * chance.f32()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_stays_between_its_limits() {
        let mut chance = Rng::with_seed(2);
        assert!((0..50).all(|_| (2.0..=5.0).contains(&between([2.0, 5.0], &mut chance))));
    }
}
