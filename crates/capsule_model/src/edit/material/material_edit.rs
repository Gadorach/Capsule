use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;
use serde::{Deserialize, Serialize};

use super::LayerEdit;
use super::layer_edit::changed;
use crate::edit::fields::{is_false, positions};
use crate::material::{AlphaTest, BlendMode, ColourSource, DepthTest, DrawTurn, Material, TextureLayer};
use crate::mesh::FaceCulling;

/// What has been changed in a material, only what is not the same having a value.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MaterialEdit {
    /// The name the player has given it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Base colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diffuse: Option<Vec3>,
    /// Colour under ambient light.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ambient: Option<Vec3>,
    /// Highlight colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub specular: Option<Vec3>,
    /// Opacity, from 0 to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha: Option<f32>,
    /// Sharpness of the highlight.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shininess: Option<f32>,
    /// Origin of the base colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour_source: Option<ColourSource>,
    /// Origin of the opacity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha_source: Option<ColourSource>,
    /// Whether lights affect it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_lit: Option<bool>,
    /// Whether it has highlights.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_specular: Option<bool>,
    /// How it mixes with what is behind it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend: Option<BlendMode>,
    /// When it is drawn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn: Option<DrawTurn>,
    /// Condition a pixel must meet to be drawn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alpha_test: Option<AlphaTest>,
    /// Where it has to be to be drawn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub depth_test: Option<DepthTest>,
    /// Whether it hides what is drawn behind it later.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub writes_depth: Option<bool>,
    /// Side left out, whatever the surfaces say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub culling: Option<FaceCulling>,
    /// Whether the side left out is the one of the surfaces again.
    #[serde(skip_serializing_if = "is_false")]
    pub follows_surfaces: bool,
    /// Which of its images it does not show any more, by their positions.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub removed_layers: BTreeSet<usize>,
    /// What is changed in the images it keeps, by their positions.
    #[serde(skip_serializing_if = "BTreeMap::is_empty", with = "positions")]
    pub layers: BTreeMap<usize, LayerEdit>,
    /// The images that are added after them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub added_layers: Vec<TextureLayer>,
}

impl MaterialEdit {
    /// What goes from a material to another one.
    #[must_use]
    pub fn between(old: &Material, new: &Material) -> Self {
        let kept = kept_layers(&old.layers, &new.layers);
        let layers = kept.iter().zip(&new.layers);
        let layers =
            layers.map(|(position, new)| (*position, LayerEdit::between(&old.layers[*position], new)));
        Self {
            name: None,
            diffuse: changed(&old.diffuse, &new.diffuse),
            ambient: changed(&old.ambient, &new.ambient),
            specular: changed(&old.specular, &new.specular),
            alpha: changed(&old.alpha, &new.alpha),
            shininess: changed(&old.shininess, &new.shininess),
            colour_source: changed(&old.colour_source, &new.colour_source),
            alpha_source: changed(&old.alpha_source, &new.alpha_source),
            is_lit: changed(&old.is_lit, &new.is_lit),
            has_specular: changed(&old.has_specular, &new.has_specular),
            blend: changed(&old.blend, &new.blend),
            turn: changed(&old.turn, &new.turn),
            alpha_test: changed(&old.alpha_test, &new.alpha_test),
            depth_test: changed(&old.depth_test, &new.depth_test),
            writes_depth: changed(&old.writes_depth, &new.writes_depth),
            culling: new.culling.filter(|_| old.culling != new.culling),
            follows_surfaces: old.culling.is_some() && new.culling.is_none(),
            removed_layers: (0..old.layers.len())
                .filter(|layer| !kept.contains(layer))
                .collect(),
            layers: layers.filter(|(_, edit)| !edit.is_none()).collect(),
            added_layers: new.layers[kept.len()..].to_vec(),
        }
    }

    /// Whether it changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// Changes a material.
    pub fn apply(&self, material: &mut Material) {
        material.diffuse = self.diffuse.unwrap_or(material.diffuse);
        material.ambient = self.ambient.unwrap_or(material.ambient);
        material.specular = self.specular.unwrap_or(material.specular);
        material.alpha = self.alpha.unwrap_or(material.alpha);
        material.shininess = self.shininess.unwrap_or(material.shininess);
        material.colour_source = self.colour_source.unwrap_or(material.colour_source);
        material.alpha_source = self.alpha_source.unwrap_or(material.alpha_source);
        material.is_lit = self.is_lit.unwrap_or(material.is_lit);
        material.has_specular = self.has_specular.unwrap_or(material.has_specular);
        material.blend = self.blend.unwrap_or(material.blend);
        material.turn = self.turn.unwrap_or(material.turn);
        material.alpha_test = self.alpha_test.unwrap_or(material.alpha_test);
        material.depth_test = self.depth_test.unwrap_or(material.depth_test);
        material.writes_depth = self.writes_depth.unwrap_or(material.writes_depth);
        material.culling = self
            .culling
            .or(material.culling)
            .filter(|_| !self.follows_surfaces);
        for (position, edit) in &self.layers {
            if let Some(layer) = material.layers.get_mut(*position) {
                edit.apply(layer);
            }
        }
        let layers = std::mem::take(&mut material.layers).into_iter().enumerate();
        let kept = layers.filter(|(position, _)| !self.removed_layers.contains(position));
        let added = self.added_layers.iter().cloned();
        material.layers = kept.map(|(_, layer)| layer).chain(added).collect();
    }

    /// Whether every image of the material that it changes is among `count` ones.
    pub(in crate::edit) fn fits(&self, count: usize) -> bool {
        let changed = self.layers.keys().chain(&self.removed_layers);
        changed.max().is_none_or(|last| *last < count)
    }

    /// The images of the model that it shows and that the material did not.
    pub(in crate::edit) fn new_textures(&self) -> impl Iterator<Item = usize> {
        let changed = self.layers.values().filter_map(|layer| layer.texture);
        changed.chain(self.added_layers.iter().map(|layer| layer.texture))
    }
}

/// Which of the old images of a material the new ones are, in the same order, the last new ones being added.
fn kept_layers(old: &[TextureLayer], new: &[TextureLayer]) -> Vec<usize> {
    let mut spare = old.len().saturating_sub(new.len());
    let mut places = 0..old.len();
    let mut kept = Vec::with_capacity(new.len());
    for layer in new {
        for place in places.by_ref() {
            if spare > 0 && old[place].texture != layer.texture {
                spare -= 1;
                continue;
            }
            kept.push(place);
            break;
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use glam::{Affine2, Vec2};

    use super::*;
    use crate::material::ColourInput;
    use crate::material::Recolouring;

    fn material() -> Material {
        let mut layer = TextureLayer::showing(3);
        layer.recolouring = Some(Recolouring {
            inputs: [ColourInput::Zero; 4],
            constant: Vec3::X,
            registers: [Vec3::Y; 2],
            sign: 1.0,
            bias: 0.0,
            scale: 1.0,
            is_clamped: true,
        });
        Material {
            culling: Some(FaceCulling::Front),
            layers: vec![layer, TextureLayer::showing(1)],
            ..Material::default()
        }
    }

    fn round_trip(old: &Material, new: &Material) -> MaterialEdit {
        let edit = MaterialEdit::between(old, new);
        let mut changed = old.clone();
        edit.apply(&mut changed);
        assert_eq!(changed, *new);
        edit
    }

    #[test]
    fn only_what_has_changed_is_kept() {
        let old = material();
        assert!(round_trip(&old, &old).is_none());
        let mut new = old.clone();
        new.diffuse = Vec3::Z;
        new.layers[1].placement = Affine2::from_translation(Vec2::X);
        let edit = round_trip(&old, &new);
        assert_eq!((edit.diffuse, edit.ambient), (Some(Vec3::Z), None));
        assert_eq!(edit.layers.keys().copied().collect::<Vec<_>>(), [1]);
        assert_eq!(edit.layers[&1].texture, None);
    }

    #[test]
    fn what_a_material_does_not_have_any_more_goes_away() {
        let old = material();
        let mut new = old.clone();
        new.culling = None;
        new.layers[0].recolouring = None;
        round_trip(&old, &new);
        new.layers.remove(0);
        let edit = round_trip(&old, &new);
        assert_eq!((edit.removed_layers, edit.layers.len()), ([0].into(), 0));
        round_trip(&new, &old);
        round_trip(&Material::default(), &old);
    }
}
