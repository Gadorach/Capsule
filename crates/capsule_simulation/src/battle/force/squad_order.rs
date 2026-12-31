use crate::input::ReserveStep;

/// Which borg of a squad fights, and which ones can still come.
#[derive(Debug, Clone)]
pub(in crate::battle) struct SquadOrder {
    members: Vec<SquadMember>,
    /// Position of the one that fights.
    current: usize,
    /// Position of the one that comes next, which is the one that fights when no other one can.
    chosen: usize,
    /// Whether they all come back once the last one is defeated.
    repeats: bool,
}

/// What has become of a borg of a squad.
#[derive(Debug, Clone, Copy, Default)]
struct SquadMember {
    has_fought: bool,
    is_defeated: bool,
    /// Hit points it has while it waits, or nothing for all of its own.
    health: Option<f32>,
}

impl SquadOrder {
    /// The order of a squad of `count` borgs whose first one fights.
    pub(in crate::battle) fn new(count: usize, repeats: bool) -> Self {
        let mut members = vec![SquadMember::default(); count];
        if let Some(first) = members.first_mut() {
            first.has_fought = true;
        }
        let mut order = Self {
            members,
            current: 0,
            chosen: 0,
            repeats,
        };
        order.choose(ReserveStep::Next);
        order
    }

    /// The order of a squad whose borgs come with some hit points.
    pub(in crate::battle) fn with_health(mut self, health: &[Option<u32>]) -> Self {
        for (member, health) in self.members.iter_mut().zip(health) {
            member.health = health.map(|health| health as f32);
        }
        self
    }

    /// Hit points of each borg while it waits, those that are defeated having none.
    pub(in crate::battle) fn remains(&self) -> impl Iterator<Item = Option<f32>> {
        let members = self.members.iter();
        members.map(|member| {
            if member.is_defeated {
                Some(0.0)
            } else {
                member.health
            }
        })
    }

    /// Position of the borg that fights, or of the last one that has.
    pub(in crate::battle) const fn current(&self) -> usize {
        self.current
    }

    /// Positions of the borgs that can still fight after this one.
    pub(in crate::battle) fn waiting(&self) -> impl Iterator<Item = usize> {
        (0..self.members.len()).filter(|&member| self.is_waiting(member))
    }

    /// Positions of the borgs that have fought, the one that fights included.
    pub(in crate::battle) fn fought(&self) -> impl Iterator<Item = usize> {
        let members = self.members.iter().enumerate();
        members
            .filter(|(_, member)| member.has_fought)
            .map(|(position, _)| position)
    }

    /// Position of the borg that comes next among those that wait, if there is one.
    pub(in crate::battle) fn chosen(&self) -> Option<usize> {
        self.is_waiting(self.chosen)
            .then(|| self.waiting().take_while(|&member| member < self.chosen).count())
    }

    /// Whether another borg can take the place of the one that fights while that one is still well.
    pub(in crate::battle) fn has_reserve(&self) -> bool {
        self.is_waiting(self.chosen)
    }

    /// Whether another borg follows the one that fights once it is defeated.
    pub(in crate::battle) fn has_next(&self) -> bool {
        self.repeats && !self.members.is_empty() || self.has_reserve()
    }

    /// Chooses another borg to come next.
    pub(in crate::battle) fn choose(&mut self, step: ReserveStep) {
        let count = self.members.len();
        let others = (1..=count).map(|distance| match step {
            ReserveStep::Next => (self.chosen + distance) % count,
            ReserveStep::Previous => (self.chosen + count - distance) % count,
        });
        let found = others.into_iter().find(|&member| self.is_waiting(member));
        self.chosen = found.unwrap_or(self.current);
    }

    /// Sends the next borg once the one that fights is defeated, if there is one.
    pub(in crate::battle) fn advance(&mut self) -> Option<usize> {
        if let Some(member) = self.members.get_mut(self.current) {
            member.is_defeated = true;
        }
        if !self.has_reserve() {
            if !self.repeats {
                return None;
            }
            for member in &mut self.members {
                (member.is_defeated, member.health) = (false, None);
            }
            self.chosen = (self.current + 1) % self.members.len().max(1);
        }
        self.send_chosen()
    }

    /// Sends the borg that was chosen in the place of the one that fights, which keeps its hit points.
    pub(in crate::battle) fn exchange(&mut self, health: f32) -> Option<usize> {
        if !self.has_reserve() {
            return None;
        }
        if let Some(member) = self.members.get_mut(self.current) {
            member.health = Some(health);
        }
        self.send_chosen()
    }

    /// Hit points the borg that fights comes with, or nothing for all of its own.
    pub(in crate::battle) fn health(&self) -> Option<f32> {
        self.members.get(self.current)?.health
    }

    fn send_chosen(&mut self) -> Option<usize> {
        self.current = self.chosen;
        self.choose(ReserveStep::Next);
        self.members.get_mut(self.current)?.has_fought = true;
        Some(self.current)
    }

    fn is_waiting(&self, member: usize) -> bool {
        member != self.current && self.members.get(member).is_some_and(|member| !member.is_defeated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(order: &SquadOrder) -> (usize, Vec<usize>, Option<usize>) {
        (order.current, order.waiting().collect(), order.chosen())
    }

    #[test]
    fn the_borgs_come_in_order_until_the_last_one() {
        let mut order = SquadOrder::new(3, false);
        assert_eq!(state(&order), (0, vec![1, 2], Some(0)));
        assert_eq!(order.advance(), Some(1));
        assert_eq!(state(&order), (1, vec![2], Some(0)));
        assert_eq!(order.advance(), Some(2));
        assert!(!order.has_next() && order.advance().is_none());
        assert!(order.fought().eq(0..3));
    }

    #[test]
    fn a_squad_that_repeats_goes_back_to_the_first_one() {
        let mut order = SquadOrder::new(3, true);
        assert!((0..4).filter_map(|_| order.advance()).eq([1, 2, 0, 1]));
        let mut alone = SquadOrder::new(1, true);
        assert!(alone.has_next() && !alone.has_reserve());
        assert_eq!(alone.advance(), Some(0));
        let mut nobody = SquadOrder::new(0, true);
        assert!(!nobody.has_next() && nobody.advance().is_none());
    }

    #[test]
    fn the_borgs_that_wait_tell_what_they_have_left() {
        let mut order = SquadOrder::new(3, false).with_health(&[Some(5), None, Some(7)]);
        assert!(order.remains().eq([Some(5.0), None, Some(7.0)]));
        assert_eq!(order.advance(), Some(1));
        assert!(order.remains().eq([Some(0.0), None, Some(7.0)]));
        order.choose(ReserveStep::Next);
        assert_eq!((order.exchange(3.0), order.health()), (Some(2), Some(7.0)));
        assert!(order.remains().eq([Some(0.0), Some(3.0), Some(7.0)]));
    }

    #[test]
    fn a_borg_that_leaves_waits_with_its_hit_points() {
        let mut order = SquadOrder::new(3, false);
        order.choose(ReserveStep::Next);
        assert_eq!(state(&order), (0, vec![1, 2], Some(1)));
        assert_eq!(order.exchange(40.0), Some(2));
        assert_eq!((state(&order), order.health()), ((2, vec![0, 1], Some(0)), None));
        order.choose(ReserveStep::Previous);
        assert_eq!(state(&order), (2, vec![0, 1], Some(1)));
        order.choose(ReserveStep::Previous);
        // The last one is defeated, and the first one comes back.
        assert_eq!(order.advance(), Some(0));
        assert_eq!(
            (state(&order), order.health()),
            ((0, vec![1], Some(0)), Some(40.0))
        );
        assert!(order.fought().eq([0, 2]));
    }
}
