use glam::Affine2;
use serde::{Deserialize, Serialize};

use crate::edit::fields::is_false;
use crate::material::{
    AlphaCombine, ColourCombine, LayerTarget, Recolouring, TextureCoordinates, TextureLayer,
};
use crate::texture::TextureWrap;

/// What has been changed in an image that a material shows, only what is not the same having a value.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayerEdit {
    /// Position of the image among those of the model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texture: Option<usize>,
    /// How it is laid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coordinates: Option<TextureCoordinates>,
    /// Where it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placement: Option<Affine2>,
    /// What is outside it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrap: Option<[TextureWrap; 2]>,
    /// What it changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<LayerTarget>,
    /// How its colours join.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<ColourCombine>,
    /// How its opacity joins.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha: Option<AlphaCombine>,
    /// How much of it there is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<f32>,
    /// How its colours change.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recolouring: Option<Recolouring>,
    /// Whether its colours do not change any more.
    #[serde(skip_serializing_if = "is_false")]
    pub keeps_colours: bool,
}

impl LayerEdit {
    /// What goes from an image to another one.
    #[must_use]
    pub fn between(old: &TextureLayer, new: &TextureLayer) -> Self {
        Self {
            texture: changed(&old.texture, &new.texture),
            coordinates: changed(&old.coordinates, &new.coordinates),
            placement: changed(&old.placement, &new.placement),
            wrap: changed(&old.wrap, &new.wrap),
            target: changed(&old.target, &new.target),
            colour: changed(&old.colour, &new.colour),
            alpha: changed(&old.alpha, &new.alpha),
            amount: changed(&old.amount, &new.amount),
            recolouring: new.recolouring.filter(|_| old.recolouring != new.recolouring),
            keeps_colours: old.recolouring.is_some() && new.recolouring.is_none(),
        }
    }

    /// Whether it changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// Changes an image.
    pub(super) fn apply(&self, layer: &mut TextureLayer) {
        layer.texture = self.texture.unwrap_or(layer.texture);
        layer.coordinates = self.coordinates.unwrap_or(layer.coordinates);
        layer.placement = self.placement.unwrap_or(layer.placement);
        layer.wrap = self.wrap.unwrap_or(layer.wrap);
        layer.target = self.target.unwrap_or(layer.target);
        layer.colour = self.colour.unwrap_or(layer.colour);
        layer.alpha = self.alpha.unwrap_or(layer.alpha);
        layer.amount = self.amount.unwrap_or(layer.amount);
        layer.recolouring = self
            .recolouring
            .or(layer.recolouring)
            .filter(|_| !self.keeps_colours);
    }
}

/// The new value of something, unless it is the old one.
pub(super) fn changed<T: Clone + PartialEq>(old: &T, new: &T) -> Option<T> {
    (old != new).then(|| new.clone())
}
