use std::sync::Arc;

use capsule_model::scene::{Fitting, SceneFile, ScreenPart};
use glam::Vec4;

use super::{Actor, LayerCamera, LightChange, LightShare, Shared, Text};

/// Actors seen from the same place, drawn over the previous layers.
#[derive(Debug, Clone)]
pub struct Layer {
    /// Whether the layer is drawn.
    pub is_visible: bool,
    /// Part of the screen it is drawn on.
    pub part: ScreenPart,
    /// Whether what it shows is made for a picture of its own, instead of for a part of one.
    pub is_alone: bool,
    /// Where what it shows goes on a picture of another shape than the original one.
    pub fitting: Fitting,
    /// Colour and opacity of what covers the previous layers, under this one.
    pub shade: Vec4,
    /// Where it is seen from.
    pub camera: LayerCamera,
    /// The scene its lights come from, if any.
    pub lights: Option<Arc<SceneFile>>,
    /// The scene its haze comes from, or nothing for the one of the lights.
    pub haze: Option<Arc<SceneFile>>,
    /// What makes its lights different from those of the scene.
    pub light_change: LightChange,
    /// Which light reaches each piece of the scene of the lights, or nothing when all of them do.
    pub light_shares: Option<Vec<LightShare>>,
    /// Whether the haze hides what is far.
    pub has_haze: bool,
    /// Whether the surfaces that let see through them are drawn from the farthest, instead of actor by actor.
    pub is_sorted: bool,
    /// Whether every surface is drawn actor by actor, the opaque ones included.
    pub is_in_turn: bool,
    /// The actors, in the order they are drawn.
    pub actors: Vec<Shared<Actor>>,
    /// The texts, drawn over the actors.
    pub texts: Vec<Shared<Text>>,
    /// How many times everything was taken away from it, after which nothing it has continues what it had.
    pub clearings: u32,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            is_visible: true,
            part: ScreenPart::WHOLE,
            is_alone: false,
            fitting: Fitting::default(),
            shade: Vec4::ZERO,
            camera: LayerCamera::default(),
            lights: None,
            haze: None,
            light_change: LightChange::default(),
            light_shares: None,
            has_haze: true,
            is_sorted: false,
            is_in_turn: false,
            actors: Vec::new(),
            texts: Vec::new(),
            clearings: 0,
        }
    }
}

impl Layer {
    /// Takes everything away from it.
    pub fn clear(&mut self) {
        self.actors.clear();
        self.texts.clear();
        self.clearings = self.clearings.wrapping_add(1);
    }

    /// Position of the only light that reaches an actor besides the one that comes from everywhere, or nothing when
    /// all of them do.
    #[must_use]
    pub fn only_light(&self, actor: &Actor) -> Option<usize> {
        let shares = self.light_shares.as_ref()?;
        let lights = self.lights.as_ref()?;
        Arc::ptr_eq(lights, &actor.scene).then(|| LightShare::light_of(shares, actor.piece))
    }
}

#[cfg(test)]
mod tests {
    use capsule_content::asset::AssetReference;

    use super::*;
    use crate::board::ModelSource;

    fn actor(scene: &Arc<SceneFile>, piece: usize) -> Actor {
        let source = ModelSource::from(AssetReference::whole(
            "panel.arc".to_owned().try_into().expect("a valid name"),
        ));
        Actor::new(source, Arc::clone(scene), piece)
    }

    #[test]
    fn the_shares_of_the_lights_only_touch_the_pieces_of_their_scene() {
        let [lit, other] = [(); 2].map(|()| Arc::new(SceneFile::default()));
        let mut layer = Layer {
            lights: Some(Arc::clone(&lit)),
            ..Layer::default()
        };
        assert_eq!(layer.only_light(&actor(&lit, 61)), None);
        layer.light_shares = Some(vec![LightShare {
            light: 1,
            pieces: vec![[61, 80]],
        }]);
        assert_eq!(layer.only_light(&actor(&lit, 61)), Some(1));
        assert_eq!(layer.only_light(&actor(&other, 61)), None);
    }

    #[test]
    fn a_layer_tells_that_everything_was_taken_away_from_it() {
        let mut layer = Layer::default();
        let before = layer.clearings;
        layer.clear();
        assert!(layer.actors.is_empty() && layer.texts.is_empty());
        assert_ne!(layer.clearings, before);
    }
}
