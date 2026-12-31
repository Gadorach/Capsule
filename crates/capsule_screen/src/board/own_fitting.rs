use capsule_model::scene::{Filling, Fitting};
use glam::Vec2;

/// What something of a layer does its own way on a picture of another shape than the original one, what it leaves out
/// being as for the rest of the layer.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OwnFitting {
    /// How it takes the room there is around it.
    pub filling: Option<Filling>,
    /// How far it goes with the sides of the picture.
    pub hold: Option<Vec2>,
    /// Where it opens, when it reaches the sides of the picture.
    pub seam: Option<f32>,
    /// Where it opens upwards, when it reaches the sides of the picture.
    pub seam_upwards: Option<f32>,
    /// How far from the middle its places that reach the sides are, when it is larger than what the original shows.
    pub rim: Option<f32>,
}

impl OwnFitting {
    /// Nothing is its own.
    pub const AS_ITS_LAYER: Self = Self {
        filling: None,
        hold: None,
        seam: None,
        seam_upwards: None,
        rim: None,
    };

    /// Where it goes in a layer.
    #[must_use]
    pub fn within(self, layer: Fitting) -> Fitting {
        Fitting {
            filling: self.filling.unwrap_or(layer.filling),
            hold: self.hold.unwrap_or(layer.hold),
            seam: self.seam.or(layer.seam),
            seam_upwards: self.seam_upwards.or(layer.seam_upwards),
            rim: self.rim.or(layer.rim),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_out_is_as_for_the_layer() {
        let layer = Fitting {
            filling: Filling::Covering,
            hold: Vec2::X,
            seam: Some(0.5),
            seam_upwards: Some(0.25),
            rim: Some(1.5),
        };
        assert_eq!(OwnFitting::AS_ITS_LAYER.within(layer), layer);
        assert_eq!(OwnFitting::default(), OwnFitting::AS_ITS_LAYER);
        let own = OwnFitting {
            hold: Some(Vec2::Y),
            ..OwnFitting::default()
        };
        assert_eq!(own.within(layer).hold, Vec2::Y);
        assert_eq!(own.within(layer).filling, Filling::Covering);
        assert_eq!(own.within(layer).seam, Some(0.5));
        assert_eq!(own.within(layer).seam_upwards, Some(0.25));
        assert_eq!(own.within(layer).rim, Some(1.5));
    }
}
