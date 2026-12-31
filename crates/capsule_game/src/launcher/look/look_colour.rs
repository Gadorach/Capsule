use egui::Color32;
use serde::Deserialize;

/// A colour of the look, as a display shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(from = "[f32; 3]")]
pub struct LookColour(Color32);

impl From<[f32; 3]> for LookColour {
    fn from(shares: [f32; 3]) -> Self {
        let [red, green, blue] = shares.map(|share| (share * f32::from(u8::MAX)).round() as u8);
        Self(Color32::from_rgb(red, green, blue))
    }
}

impl From<LookColour> for Color32 {
    fn from(LookColour(colour): LookColour) -> Self {
        colour
    }
}

impl From<LookColour> for [u8; 3] {
    fn from(LookColour(colour): LookColour) -> Self {
        [colour.r(), colour.g(), colour.b()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_told_by_shares() {
        let colour = LookColour::from([0.0, 0.5, 1.2]);
        assert_eq!(Color32::from(colour), Color32::from_rgb(0, 128, 255));
        assert_eq!(<[u8; 3]>::from(colour), [0, 128, 255]);
    }
}
