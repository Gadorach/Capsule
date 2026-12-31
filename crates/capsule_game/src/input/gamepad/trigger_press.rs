use super::super::bindings::TriggerTravel;

/// Tells whether a trigger counts as a pressed button.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TriggerPress {
    /// Where the trigger is thought to rest.
    rest: f32,
}

impl TriggerPress {
    /// Follows the trigger, from 0 when it is free to 1 when it is down, and tells whether it is pressed.
    pub fn follow(&mut self, travel: TriggerTravel, position: f32) -> bool {
        self.rest = self.rest.max(position - travel.follow).min(position);
        position - self.rest >= travel.press
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRAVEL: TriggerTravel = TriggerTravel {
        press: 0.2,
        follow: 0.25,
    };

    #[test]
    fn a_trigger_is_released_as_soon_as_it_goes_back() {
        let mut trigger = TriggerPress::default();
        let positions = [0.0, 0.1, 0.3, 1.0, 0.98, 0.9, 0.8, 1.0, 0.0];
        let pressed = positions.map(|position| trigger.follow(TRAVEL, position));
        assert_eq!(
            pressed,
            [false, false, true, true, true, false, false, true, false]
        );
    }

    #[test]
    fn a_trigger_that_never_comes_back_to_nothing_can_be_pressed() {
        let mut trigger = TriggerPress::default();
        trigger.follow(TRAVEL, 0.15);
        trigger.follow(TRAVEL, 0.12);
        assert!(!trigger.follow(TRAVEL, 0.15));
        assert!(trigger.follow(TRAVEL, 0.35));
    }
}
