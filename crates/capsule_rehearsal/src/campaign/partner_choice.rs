use std::collections::BTreeMap;

use capsule_screen::input::ScreenButton;
use rhai::INT;

/// Ticks after which a button that changes nothing has shown every partner.
const LOOK_TICKS: u32 = 240;

/// A player who looks at every partner there is, then takes the one who has fought with him the least.
#[derive(Debug, Default)]
pub(super) struct PartnerChoice {
    /// The partners of this choice, by number, 0 being nobody.
    offered: Vec<INT>,
    has_looked: bool,
    /// Ticks since another partner has appeared.
    still: u32,
    /// Battles with each partner who was chosen.
    battles: BTreeMap<INT, u32>,
}

impl PartnerChoice {
    /// What to press while a partner is shown.
    pub(super) fn answer(&mut self, shown: INT) -> ScreenButton {
        if !self.has_looked {
            self.look(shown);
        }
        if self.has_looked && self.wanted() == Some(shown) {
            ScreenButton::Confirm
        } else {
            ScreenButton::Right
        }
    }

    fn look(&mut self, shown: INT) {
        if self.offered.last() == Some(&shown) {
            self.still += 1;
            self.has_looked = self.still > LOOK_TICKS;
        } else if self.offered.contains(&shown) {
            self.has_looked = true;
        } else {
            self.offered.push(shown);
            self.still = 0;
        }
    }

    fn wanted(&self) -> Option<INT> {
        let offered = self.offered.iter().copied();
        offered.min_by_key(|partner| self.battles.get(partner).copied().unwrap_or_default())
    }

    /// Leaves with a partner, and tells whether it was a choice.
    pub(super) fn leave(&mut self, partner: INT) -> bool {
        let is_chosen = !self.offered.is_empty();
        if is_chosen {
            *self.battles.entry(partner).or_default() += 1;
        }
        self.offered.clear();
        self.has_looked = false;
        self.still = 0;
        is_chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Goes around the partners until one is accepted.
    fn chosen(choice: &mut PartnerChoice, partners: &[INT]) -> INT {
        let mut place = 0;
        while choice.answer(partners[place]) == ScreenButton::Right {
            place = (place + 1) % partners.len();
        }
        assert!(choice.leave(partners[place]));
        partners[place]
    }

    #[test]
    fn every_partner_fights_in_turn() {
        let mut choice = PartnerChoice::default();
        let fought: Vec<INT> = (0..4).map(|_| chosen(&mut choice, &[1, 0, 2])).collect();
        assert_eq!(fought, [1, 0, 2, 1]);
        assert_eq!(chosen(&mut choice, &[5]), 5);
    }

    #[test]
    fn a_mission_with_its_own_partner_is_no_choice() {
        assert!(!PartnerChoice::default().leave(3));
    }
}
