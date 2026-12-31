use capsule_model::animation::ChannelKind;
use capsule_model::scene::{LayerProperty, MaterialProperty};
use capsule_modelling::movement::KeyProperty;

use crate::interface::InterfaceTexts;

/// The name of what a key changes, that of a texture having its number in the material.
pub fn property_name(texts: &InterfaceTexts, property: KeyProperty) -> String {
    let title = texts.interface(property_title(property));
    match property {
        KeyProperty::Material {
            property: MaterialProperty::Layer { layer, .. },
            ..
        } => format!("{}. {title}", layer + 1),
        KeyProperty::Material { .. } | KeyProperty::Joint { .. } => title.to_owned(),
    }
}

/// Name of the text of what a key changes.
const fn property_title(property: KeyProperty) -> &'static str {
    match property {
        KeyProperty::Joint { kind, .. } => channel_title(kind),
        KeyProperty::Material { property, .. } => material_title(property),
    }
}

/// Name of the text of what a movement changes of a joint.
pub const fn channel_title(kind: ChannelKind) -> &'static str {
    match kind {
        ChannelKind::Position => "position",
        ChannelKind::Rotation => "rotation",
        ChannelKind::Size => "size",
    }
}

/// Name of the text of what a movement changes of a material.
pub const fn material_title(property: MaterialProperty) -> &'static str {
    match property {
        MaterialProperty::Diffuse => "colour",
        MaterialProperty::Ambient => "ambient",
        MaterialProperty::Specular => "shine_colour",
        MaterialProperty::Transparency => "opacity",
        MaterialProperty::Layer { property, .. } => layer_title(property),
    }
}

/// Name of the text of what a movement changes of a texture.
pub const fn layer_title(property: LayerProperty) -> &'static str {
    match property {
        LayerProperty::Image => "image",
        LayerProperty::Position => "position",
        LayerProperty::Size => "size",
        LayerProperty::Rotation => "rotation",
        LayerProperty::Amount => "amount",
        LayerProperty::Constant => "layer_colour_1",
        LayerProperty::FirstRegister => "layer_colour_2",
        LayerProperty::SecondRegister => "layer_colour_3",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn everything_a_key_changes_has_its_own_name() {
        let titles = ChannelKind::ALL.map(channel_title);
        assert_eq!(titles.iter().collect::<BTreeSet<_>>().len(), titles.len());
        let titles = MaterialProperty::OWN.map(material_title);
        assert_eq!(titles.iter().collect::<BTreeSet<_>>().len(), titles.len());
        let titles = LayerProperty::ALL.map(layer_title);
        assert_eq!(titles.iter().collect::<BTreeSet<_>>().len(), titles.len());
    }
}
