use std::fmt::{self, Debug, Formatter};

use rayon::prelude::*;

/// Units one thread takes at once: the next one can then go to another thread, however long this one takes.
const UNITS_BY_TASK: usize = 1;

/// Where the units of a battle think and act, which changes nothing but the time it takes.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum UnitThreads {
    /// On the thread of the battle, the fastest when several battles share the processor.
    #[default]
    One,
    /// On all the threads of the processor, the fastest for a battle that is alone.
    Several,
}

impl Debug for UnitThreads {
    /// Writes nothing of it, since two battles can be the same without it.
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("UnitThreads").finish_non_exhaustive()
    }
}

impl UnitThreads {
    /// Does something with each unit, and gives the outcomes in the order of the units.
    pub(super) fn map<Unit: Send, Outcome: Send>(
        self,
        units: Vec<Unit>,
        act: impl Fn(Unit) -> Outcome + Sync,
    ) -> Vec<Outcome> {
        match self {
            Self::One => units.into_iter().map(act).collect(),
            Self::Several if units.len() < 2 => units.into_iter().map(act).collect(),
            Self::Several if units.len() == 2 => {
                let mut pair = units.into_iter();
                let a = pair.next().unwrap();
                let b = pair.next().unwrap();
                let (a, b) = rayon::join(|| act(a), || act(b));
                vec![a, b]
            }
            Self::Several => {
                let units = units.into_par_iter().with_max_len(UNITS_BY_TASK);
                units.map(&act).collect()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_outcomes_keep_the_order_of_the_units() {
        let units: Vec<u32> = (0..100).collect();
        let [one, several] = [UnitThreads::One, UnitThreads::Several]
            .map(|threads| threads.map(units.clone(), |unit| unit * 2));
        assert_eq!(one, several);
        assert!(one.iter().copied().eq((0..200).step_by(2)));
    }
}
