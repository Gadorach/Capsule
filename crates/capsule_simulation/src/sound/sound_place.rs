use capsule_content::definition::audio::SoundPlacement;

/// How a sound is heard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundPlace {
    /// How loud it is, from 0 to 1.
    pub volume: f32,
    /// Its place from the left, -1, to the right, 1.
    pub pan: f32,
}

impl SoundPlace {
    /// How a sound that comes from nowhere is heard.
    pub const fn everywhere() -> Self {
        Self {
            volume: 1.0,
            pan: 0.0,
        }
    }

    /// Attenuate in the discrete steps used by the battle rules.
    pub fn at(placement: SoundPlacement, distance: Option<f32>, pan: f32) -> Self {
        let SoundPlacement {
            steps,
            step_distance,
            most_lost_steps,
            ..
        } = placement;
        let lost = distance.map_or(most_lost_steps, |distance| {
            (distance / step_distance).min(most_lost_steps).trunc()
        });
        Self {
            volume: (steps - lost) / steps,
            pan,
        }
    }
}
