use super::{ColourTrack, LayerAnimation, MaterialProperty};
use crate::animation::Track;
use crate::material::{Dye, Material, TexturePlacement};

/// How a material changes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MaterialAnimation {
    /// Position of the material in the model.
    pub material: usize,
    /// Colour under ambient light.
    pub ambient: ColourTrack,
    /// Base colour.
    pub diffuse: ColourTrack,
    /// Highlight colour.
    pub specular: ColourTrack,
    /// Transparency, the opposite of the opacity.
    pub transparency: Track,
    /// Changes of its textures.
    pub layers: Vec<LayerAnimation>,
}

impl MaterialAnimation {
    /// The material as it is at a moment, `rest` being the one that does not change.
    #[must_use]
    pub fn sample(&self, frame: f32, rest: &Material) -> Material {
        let mut material = rest.clone();
        material.ambient = self.ambient.sample(frame, rest.ambient);
        material.diffuse = self.diffuse.sample(frame, rest.diffuse);
        material.specular = self.specular.sample(frame, rest.specular);
        if let Some(transparency) = self.transparency.sample(frame) {
            material.alpha = (1.0 - transparency).clamp(0.0, 1.0);
        }
        for animation in &self.layers {
            if let Some(layer) = material.layers.get_mut(animation.layer) {
                animation.apply(frame, layer);
            }
        }
        material
    }

    /// The numbers of something it changes at a moment, `rest` being the material that does not change.
    ///
    /// Those that it does not have are 0.
    #[must_use]
    pub fn numbers(&self, property: MaterialProperty, frame: f32, rest: &Material) -> [f32; 3] {
        let mut numbers = property.at_rest(rest, self);
        for (number, track) in numbers.iter_mut().zip(property.tracks(self)) {
            *number = track.sample(frame).unwrap_or(*number);
        }
        numbers
    }

    /// What it changes, which is what has keys.
    pub fn properties(&self) -> impl Iterator<Item = MaterialProperty> {
        let layers = self.layers.iter().map(|layer| layer.layer + 1).max();
        let all = MaterialProperty::all(layers.unwrap_or_default());
        all.filter(|property| property.tracks(self).iter().any(|track| !track.keys.is_empty()))
    }

    /// What it does to a texture, which does nothing when it did not change it yet.
    ///
    /// `rest` is how the texture is placed when it does not move.
    pub fn layer_mut(&mut self, layer: usize, rest: TexturePlacement) -> &mut LayerAnimation {
        let known = self.layers.iter().position(|animation| animation.layer == layer);
        let place = known.unwrap_or_else(|| {
            let mut layers = self.layers.iter();
            let next = layers.position(|animation| animation.layer > layer);
            let place = next.unwrap_or(self.layers.len());
            self.layers.insert(place, LayerAnimation::still(layer, rest));
            place
        });
        &mut self.layers[place]
    }

    /// Leaves out the textures that it does not change, the others being in order, and tells whether it changes
    /// something.
    pub(super) fn drop_still_layers(&mut self) -> bool {
        self.layers.retain(|layer| !layer.is_still());
        self.layers.sort_by_key(|layer| layer.layer);
        self.properties().next().is_some()
    }

    /// Whether it changes a texture, or one that comes after it.
    pub(super) fn changes_from(&self, layer: usize) -> bool {
        self.layers
            .iter()
            .any(|own| own.layer >= layer && !own.is_still())
    }

    /// Follows the material that loses a texture: what it does to this one goes, and what it does to the next ones
    /// follows them.
    pub(super) fn remove_layer(&mut self, layer: usize) {
        self.layers.retain(|own| own.layer != layer);
        for own in self.layers.iter_mut().filter(|own| own.layer > layer) {
            own.layer -= 1;
        }
    }

    /// Dyes the colours it gives, `rest` being the material that does not change, before the dyes.
    pub(super) fn dye(&mut self, rest: &Material, dyes: &[Dye]) {
        self.ambient.dye(rest.ambient, dyes);
        self.diffuse.dye(rest.diffuse, dyes);
        self.specular.dye(rest.specular, dyes);
        for animation in &mut self.layers {
            let layer = rest.layers.get(animation.layer);
            if let Some(recolouring) = layer.and_then(|layer| layer.recolouring.as_ref()) {
                animation.dye(recolouring, dyes);
            }
        }
    }
}
