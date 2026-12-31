use super::UnitState;

impl UnitState {
    /// Loses its speed when a step of its sequences has asked for it since the last time.
    pub(crate) fn follow_stops(&mut self) {
        let stops = self.layers_mut().map(|layer| std::mem::take(&mut layer.stops));
        // Every layer forgets what it has asked for.
        if stops.fold(false, |stops, layer| stops | layer) {
            self.speed = 0.0;
            self.acceleration = 0.0;
            self.vertical_speed = 0.0;
            self.gravity = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_that_stops_the_unit_takes_its_speed_once() {
        let moving = || UnitState {
            speed: 12.0,
            acceleration: 1.0,
            vertical_speed: 3.0,
            gravity: -0.5,
            ..UnitState::default()
        };
        let mut unit = moving();
        unit.follow_stops();
        assert_eq!(unit, moving());
        unit.body.stops = true;
        unit.follow_stops();
        assert_eq!(unit, UnitState::default());
    }
}
