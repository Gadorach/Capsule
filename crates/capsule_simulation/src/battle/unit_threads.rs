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
    /// Run at most two AI tasks while drawing the previous tick, then use
    /// the whole pool for movement. The Vita has three application cores.
    PairedAi,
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
            _ if units.len() < 2 => units.into_iter().map(act).collect(),
            _ if units.len() == 2 => {
                let mut pair = units.into_iter();
                let a = pair.next().unwrap();
                let b = pair.next().unwrap();
                let (a, b) = rayon::join(|| act(a), || act(b));
                vec![a, b]
            }
            Self::Several | Self::PairedAi => {
                let units = units.into_par_iter().with_max_len(UNITS_BY_TASK);
                units.map(&act).collect()
            }
        }
    }

    /// Only ready minds are passed here. Avoid one Rayon job per fighter
    /// when two batches can cover the same work with a single join.
    pub(super) fn decide<T: Send>(self, jobs: &mut [T], decide: impl Fn(&mut T) + Sync) {
        let run = |batch: &mut [T]| batch.iter_mut().for_each(&decide);
        match self {
            Self::One => run(jobs),
            _ if jobs.len() < 2 => run(jobs),
            Self::PairedAi => {
                let (a, b) = jobs.split_at_mut(jobs.len().div_ceil(2));
                rayon::join(|| run(a), || run(b));
            }
            Self::Several => jobs.par_iter_mut().with_max_len(UNITS_BY_TASK).for_each(&decide),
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

    #[test]
    fn paired_ai_visits_every_ready_slot_exactly_once() {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(3).build().unwrap();
        pool.install(|| {
            for n in 0..=9 {
                let mut jobs: Vec<_> = (0..n).map(|id| (id, 0)).collect();
                UnitThreads::PairedAi.decide(&mut jobs, |(id, value)| *value += *id + 1);
                assert!(jobs.into_iter().enumerate().all(|(i, job)| job == (i, i + 1)));
            }
        });
    }
}
