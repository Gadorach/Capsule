use super::{ColourTrack, LayerProperty, PieceAnimation};
use crate::animation::Track;
use crate::material::{Dye, Recolouring, TextureLayer, TexturePlacement};

/// How a texture of a material changes.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerAnimation {
    /// Position of the texture in the material.
    pub layer: usize,
    /// How the texture is placed when it does not move.
    pub rest: TexturePlacement,
    /// Position of the image shown, in the images of the model.
    pub image: Track,
    /// Move, across and down.
    pub translation: [Track; 2],
    /// Size, across and down.
    pub scale: [Track; 2],
    /// Turn, in radians.
    pub rotation: Track,
    /// Amount used by the blending operations.
    pub amount: Track,
    /// Constant of the colour equation.
    pub constant: ColourTrack,
    /// Registers of the colour equation.
    pub registers: [ColourTrack; 2],
}

impl LayerAnimation {
    /// A texture that does not change.
    pub(super) fn still(layer: usize, rest: TexturePlacement) -> Self {
        Self {
            layer,
            rest,
            image: Track::default(),
            translation: Default::default(),
            scale: Default::default(),
            rotation: Track::default(),
            amount: Track::default(),
            constant: ColourTrack::default(),
            registers: Default::default(),
        }
    }

    /// Changes the texture as it is at a moment.
    pub(super) fn apply(&self, frame: f32, layer: &mut TextureLayer) {
        if let Some(image) = self.image.sample(frame) {
            layer.texture = image as usize;
        }
        if self.is_moving() {
            let mut placement = self.rest;
            for axis in 0..self.translation.len() {
                if let Some(translation) = self.translation[axis].sample(frame) {
                    placement.translation[axis] = translation;
                }
                if let Some(scale) = self.scale[axis].sample(frame) {
                    placement.scale[axis] = scale;
                }
            }
            placement.rotation = self.rotation.sample(frame).unwrap_or(placement.rotation);
            layer.placement = placement.affine();
        }
        layer.amount = self.amount.sample(frame).unwrap_or(layer.amount);
        if let Some(recolouring) = &mut layer.recolouring {
            recolouring.constant = self.constant.sample(frame, recolouring.constant);
            for (value, track) in recolouring.registers.iter_mut().zip(&self.registers) {
                *value = track.sample(frame, *value);
            }
        }
    }

    /// Whether it moves, turns or sizes the texture.
    fn is_moving(&self) -> bool {
        let tracks = self.translation.iter().chain(&self.scale).chain([&self.rotation]);
        tracks.into_iter().any(|track| !track.keys.is_empty())
    }

    /// Whether it changes nothing.
    pub(super) fn is_still(&self) -> bool {
        let mut tracks = LayerProperty::ALL
            .into_iter()
            .flat_map(|property| property.tracks(self));
        tracks.all(|track| track.keys.is_empty())
    }

    /// How a texture of a material is placed when it does not move, which the movements that change it tell exactly.
    ///
    /// A texture that is not at its place any more is found among the others of the material.
    /// One that is placed in another way keeps its copies.
    pub(crate) fn placement_at_rest<'a>(
        movements: impl IntoIterator<Item = &'a PieceAnimation>,
        material: usize,
        number: usize,
        layer: &TextureLayer,
    ) -> TexturePlacement {
        let changes = movements.into_iter().flat_map(|movement| &movement.materials);
        let changes = changes.filter(|change| change.material == material);
        let layers = changes.flat_map(|change| &change.layers);
        let (own, others): (Vec<_>, Vec<_>) = layers.partition(|change| change.layer == number);
        let mut known = own.iter().chain(&others).map(|change| change.rest);
        let known = known.find(|rest| rest.affine() == layer.placement);
        known.unwrap_or_else(|| {
            let placement = TexturePlacement::of_layer(layer);
            let repeat = own.first().map(|change| change.rest.repeat);
            repeat.map_or(placement, |repeat| placement.repeated(repeat))
        })
    }

    /// Dyes the colours it gives, `rest` holding those that do not change, before the dyes.
    pub(super) fn dye(&mut self, rest: &Recolouring, dyes: &[Dye]) {
        self.constant.dye(rest.constant, dyes);
        for (track, &colour) in self.registers.iter_mut().zip(&rest.registers) {
            track.dye(colour, dyes);
        }
    }
}
