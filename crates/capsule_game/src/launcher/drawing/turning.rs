/// Ticks of the game in a second, which the turns of the look are told by.
const TICKS_PER_SECOND: f64 = 60.0;
/// Degrees of a whole turn.
const WHOLE_TURN: f64 = 360.0;

/// The angle of something that turns by some degrees at each tick, after some seconds.
pub fn turned(first: f32, turn: f32, seconds: f64) -> f32 {
    let angle = f64::from(first) + f64::from(turn) * seconds * TICKS_PER_SECOND;
    (angle % WHOLE_TURN) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn something_that_turns_comes_back() {
        assert_eq!(turned(10.0, 0.5, 2.0), 70.0);
        assert_eq!(turned(0.0, -1.0, 7.0), -60.0);
        assert_eq!(turned(0.0, 1.0, 6_000_000.0), 0.0);
    }
}
