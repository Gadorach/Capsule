use egui::InputState;

/// Longest time that a movement goes on for in a picture, in seconds, as after a model that took long to open.
const LONGEST_STEP: f32 = 0.1;

/// Seconds that have passed since the last picture, for the movement that is played.
///
/// `stable_dt` is a guess for every picture that the interface has not asked for itself.
pub(super) fn playing_time(input: &InputState) -> f32 {
    input.unstable_dt.min(LONGEST_STEP)
}

#[cfg(test)]
mod tests {
    use egui::{Context, RawInput};

    use super::*;

    /// Seconds that a movement goes on for while some pictures are shown at a rate.
    fn played(pictures: u32, rate: f64) -> f32 {
        let context = Context::default();
        let mut sum = 0.0;
        for picture in 0..=pictures {
            let input = RawInput {
                time: Some(f64::from(picture) / rate),
                ..RawInput::default()
            };
            let mut shown = context.run_ui(input, |ui| {
                if picture > 0 {
                    sum += ui.input(playing_time);
                }
            });
            shown.textures_delta.clear();
        }
        sum
    }

    #[test]
    fn a_movement_lasts_as_long_whatever_the_number_of_pictures() {
        for rate in [30, 60, 144, 500] {
            let seconds = played(rate, rate.into());
            assert!((seconds - 1.0).abs() < 1e-3, "{rate}: {seconds}");
        }
    }

    #[test]
    fn a_movement_does_not_jump_after_a_long_picture() {
        assert_eq!(played(1, 0.5), LONGEST_STEP);
    }
}
