use super::SeatControl;

/// Who has a borg of a battle, and which view shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatOrder {
    /// Who plays the borg.
    pub control: SeatControl,
    /// Position of its view, or nothing for one of those that are left.
    pub view: Option<usize>,
}

impl SeatOrder {
    /// Gives the borg of the first view to whoever is there when no player has any borg.
    pub fn settle(orders: &mut [Self]) {
        let is_played = orders.iter().any(|order| order.control != SeatControl::Nobody);
        let first = Self::share(orders, 1).into_iter().flatten().next();
        if let Some(position) = first.filter(|_| !is_played) {
            orders[position].control = SeatControl::Anyone;
        }
    }

    /// Position of the borg each view shows, or nothing for a view without any.
    ///
    /// The views left by those who have asked for one go to the players in the order of their controllers,
    /// then to the machine.
    pub fn share(orders: &[Self], view_count: usize) -> Vec<Option<usize>> {
        let mut views = vec![None; view_count];
        let mut others = Vec::new();
        for (position, order) in orders.iter().enumerate() {
            match order.view.and_then(|view| views.get_mut(view)) {
                Some(view) if view.is_none() => *view = Some(position),
                _ => others.push(position),
            }
        }
        others.sort_by_key(|position| orders[*position].control);
        let free = views.iter_mut().filter(|view| view.is_none());
        for (view, position) in free.zip(others) {
            *view = Some(position);
        }
        views
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn order(control: SeatControl, view: Option<usize>) -> SeatOrder {
        SeatOrder { control, view }
    }

    #[test]
    fn the_players_come_first_when_nobody_asks_for_a_view() {
        let orders = [
            order(SeatControl::Port(2), None),
            order(SeatControl::Nobody, None),
            order(SeatControl::Port(0), None),
        ];
        assert_eq!(SeatOrder::share(&orders, 2), [Some(2), Some(0)]);
        assert_eq!(SeatOrder::share(&orders, 4), [Some(2), Some(0), Some(1), None]);
    }

    #[test]
    fn a_borg_has_the_view_it_asks_for() {
        let orders = [
            order(SeatControl::Port(0), Some(3)),
            order(SeatControl::Port(1), Some(0)),
            order(SeatControl::Nobody, Some(1)),
        ];
        assert_eq!(SeatOrder::share(&orders, 4), [Some(1), Some(2), None, Some(0)]);
    }

    #[test]
    fn the_borg_that_is_seen_is_for_whoever_is_there_when_the_machine_plays_alone() {
        let mut orders = [
            order(SeatControl::Nobody, None),
            order(SeatControl::Nobody, Some(0)),
        ];
        SeatOrder::settle(&mut orders);
        assert_eq!(
            orders.map(|order| order.control),
            [SeatControl::Nobody, SeatControl::Anyone]
        );

        let mut played = [
            order(SeatControl::Nobody, Some(0)),
            order(SeatControl::Port(1), Some(1)),
        ];
        let before = played;
        SeatOrder::settle(&mut played);
        assert_eq!(played, before);
        SeatOrder::settle(&mut []);
    }

    #[test]
    fn a_view_that_is_taken_or_missing_is_left() {
        let orders = [
            order(SeatControl::Port(0), Some(1)),
            order(SeatControl::Port(1), Some(1)),
            order(SeatControl::Port(2), Some(7)),
        ];
        assert_eq!(SeatOrder::share(&orders, 3), [Some(1), Some(0), Some(2)]);
    }
}
