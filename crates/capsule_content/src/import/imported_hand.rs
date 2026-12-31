use super::hand::Hand;
use super::imported_hands::ImportedHands;
use crate::definition::borg::part::ShownPart;

/// A part that is a hand, among those the model has for a side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ImportedHand {
    pub(super) side: Hand,
    /// Its position after the first one of those that are shown together.
    pub(super) position: usize,
    /// How many hands the borg has on this side.
    pub(super) count: usize,
}

impl ImportedHand {
    /// What it shows when an animation asks for these hands, or nothing when it leaves the usual one.
    ///
    /// A number beyond the hands of the side leaves it empty.
    pub(super) fn shown(self, hands: ImportedHands) -> Option<ShownPart> {
        let first = match self.side {
            Hand::Left => hands.left,
            Hand::Right => hands.right,
        }?;
        Some(if first < self.count {
            ShownPart::Part(first + self.position)
        } else {
            ShownPart::NOTHING
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_beyond_the_hands_of_a_side_shows_none() {
        let hand = |side, position| ImportedHand {
            side,
            position,
            count: 4,
        };
        let shown = |hand: ImportedHand, left, right| hand.shown(ImportedHands { left, right });
        assert_eq!(
            shown(hand(Hand::Left, 0), Some(3), None),
            Some(ShownPart::Part(3))
        );
        assert_eq!(
            shown(hand(Hand::Left, 1), Some(3), None),
            Some(ShownPart::Part(4))
        );
        assert_eq!(
            shown(hand(Hand::Left, 0), Some(4), Some(0)),
            Some(ShownPart::NOTHING)
        );
        assert_eq!(
            shown(hand(Hand::Right, 0), Some(4), Some(0)),
            Some(ShownPart::Part(0))
        );
        assert_eq!(shown(hand(Hand::Right, 0), Some(4), None), None);
    }
}
