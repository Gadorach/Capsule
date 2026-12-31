use std::collections::{BTreeSet, VecDeque};

use capsule_content::definition::obstacle::ObstacleTurns;

/// Which groups of obstacles are there, and which ones come next.
#[derive(Debug, Clone)]
pub(super) struct GroupTurns {
    rules: ObstacleTurns,
    /// Those that are there, the one that has come first being the first.
    there: VecDeque<usize>,
    /// The others, in the order they come.
    waiting: VecDeque<usize>,
    /// Ticks before the next change.
    ticks_left: u32,
}

/// A group that goes, and the one that comes in its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct GroupChange {
    pub(super) goes: usize,
    pub(super) comes: usize,
}

impl GroupTurns {
    /// Starts with the first groups.
    pub(super) fn new(rules: ObstacleTurns, groups: impl IntoIterator<Item = usize>) -> Self {
        let mut there: VecDeque<_> = groups.into_iter().collect::<BTreeSet<_>>().into_iter().collect();
        let waiting = there.split_off(rules.groups.min(there.len()));
        Self {
            rules,
            there,
            waiting,
            ticks_left: rules.ticks,
        }
    }

    pub(super) fn is_there(&self, group: usize) -> bool {
        self.there.contains(&group)
    }

    /// Lets a tick pass, `is_left` telling whether anything of a group still stands.
    ///
    /// A group with nothing left goes at once.
    pub(super) fn advance(&mut self, is_left: impl Fn(usize) -> bool) -> Option<GroupChange> {
        self.ticks_left = self.ticks_left.saturating_sub(1);
        let broken = self.there.iter().position(|group| !is_left(*group));
        let is_time = self.ticks_left == 0 && !self.waiting.is_empty();
        let leaving = broken.or_else(|| is_time.then_some(0))?;
        if broken.is_none() {
            self.ticks_left = self.rules.ticks;
        }
        let goes = self.there.remove(leaving)?;
        self.waiting.push_back(goes);
        let comes = self.waiting.pop_front()?;
        self.there.push_back(comes);
        Some(GroupChange { goes, comes })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: ObstacleTurns = ObstacleTurns { groups: 2, ticks: 3 };

    fn changes(turns: &mut GroupTurns, ticks: usize) -> Vec<Option<(usize, usize)>> {
        let changes = (0..ticks).map(|_| turns.advance(|_| true));
        changes
            .map(|change| change.map(|change| (change.goes, change.comes)))
            .collect()
    }

    #[test]
    fn the_oldest_group_leaves_its_place_to_the_next_one() {
        let mut turns = GroupTurns::new(RULES, [4, 0, 2, 0]);
        assert!(turns.is_there(0) && turns.is_there(2) && !turns.is_there(4));
        let expected = [None, None, Some((0, 4)), None, None, Some((2, 0))];
        assert_eq!(changes(&mut turns, 6), expected);
    }

    #[test]
    fn a_group_with_nothing_left_goes_at_once() {
        let mut turns = GroupTurns::new(RULES, [0, 1, 2]);
        let change = turns.advance(|group| group != 1);
        assert_eq!(change, Some(GroupChange { goes: 1, comes: 2 }));
        // The turn of the others goes on.
        assert_eq!(changes(&mut turns, 2), [None, Some((0, 1))]);
    }

    #[test]
    fn groups_that_are_all_there_only_come_back_once_broken() {
        let mut turns = GroupTurns::new(RULES, [0, 1]);
        assert_eq!(changes(&mut turns, 9), [None; 9]);
        let change = turns.advance(|group| group != 0);
        assert_eq!(change, Some(GroupChange { goes: 0, comes: 0 }));
    }
}
