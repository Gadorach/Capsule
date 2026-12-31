use egui::Color32;

/// Largest level of a colour as the interface has it.
const FULL: f32 = 255.0;

/// The levels of a colour of the game, which are the ones the screen shows.
pub fn levels_of(colour: [f32; 3]) -> [u8; 3] {
    colour.map(|level| (level.clamp(0.0, 1.0) * FULL).round() as u8)
}

/// The colour of the game that has some levels.
pub fn colour_of(levels: [u8; 3]) -> [f32; 3] {
    levels.map(|level| f32::from(level) / FULL)
}

/// A colour of the game as the interface draws it.
pub fn shown_colour(colour: [f32; 3]) -> Color32 {
    let [red, green, blue] = levels_of(colour);
    Color32::from_rgb(red, green, blue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_the_one_of_its_levels() {
        assert_eq!(levels_of([0.0, 0.5, 1.5]), [0, 128, 255]);
        let levels = [3, 77, 250];
        assert_eq!(levels_of(colour_of(levels)), levels);
        assert_eq!(shown_colour([1.0, 0.0, 0.0]), Color32::from_rgb(255, 0, 0));
    }
}
