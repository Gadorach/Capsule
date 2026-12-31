use glam::Vec3;

use crate::animation::VectorTrack;
use crate::material::Dye;

/// How a colour changes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ColourTrack {
    /// Its red, its green and its blue, before any dye.
    pub channels: VectorTrack,
    /// The colour that does not change, before the dyes, if there are any.
    undyed: Option<Vec3>,
    dyes: Vec<Dye>,
}

impl ColourTrack {
    /// The colour at a frame, `rest` being the one that does not change.
    pub(super) fn sample(&self, frame: f32, rest: Vec3) -> Vec3 {
        let is_still = self.channels.axes.iter().all(|axis| axis.keys.is_empty());
        if is_still {
            return rest;
        }
        let colour = self.channels.sample(frame, self.undyed.unwrap_or(rest));
        Dye::first_of(&self.dyes, colour)
    }

    /// Dyes the colour at every frame, `rest` being the one that does not change, before the dyes.
    pub(super) fn dye(&mut self, rest: Vec3, dyes: &[Dye]) {
        self.undyed = Some(rest);
        self.dyes = dyes.to_vec();
    }
}

impl From<VectorTrack> for ColourTrack {
    fn from(channels: VectorTrack) -> Self {
        Self {
            channels,
            ..Self::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::{Interpolation, Keyframe, Track};

    /// Red becomes blue.
    const BLUE: Dye = Dye {
        hues: [330.0, 30.0],
        least_saturation: 0.3,
        turn: 240.0,
        saturation: 1.0,
        brightness: 1.0,
    };

    /// Red that goes away.
    fn track() -> ColourTrack {
        let key = |frame, value| Keyframe {
            frame,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Linear,
        };
        let red = Track {
            keys: vec![key(0.0, 1.0), key(10.0, 0.0)],
        };
        ColourTrack::from(VectorTrack {
            axes: [red, Track::default(), Track::default()],
        })
    }

    #[test]
    fn a_colour_is_dyed_at_every_frame() {
        let mut track = track();
        assert_eq!(track.sample(5.0, Vec3::ZERO), Vec3::new(0.5, 0.0, 0.0));
        track.dye(Vec3::ZERO, &[BLUE]);
        // The colour of the dyed material does not count.
        let colours = [0.0, 5.0].map(|frame| track.sample(frame, Vec3::ONE));
        assert!(colours[0].abs_diff_eq(Vec3::Z, 1e-5));
        assert!(colours[1].abs_diff_eq(Vec3::new(0.0, 0.0, 0.5), 1e-5));
    }

    #[test]
    fn a_colour_that_does_not_change_is_the_one_of_the_material() {
        let mut track = ColourTrack::default();
        track.dye(Vec3::X, &[BLUE]);
        assert_eq!(track.sample(0.0, Vec3::Y), Vec3::Y);
    }
}
