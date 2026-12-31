use std::collections::{BTreeMap, BTreeSet};

use capsule_model::animation::Keyframe;
use capsule_model::material::TexturePlacement;
use capsule_model::scene::{MaterialProperty, PieceAnimation};

use super::track_edit::{drop_key, find_key};
use super::{KeyOwner, KeyPlace, KeyProperty, KeySelection, KeyTarget, KeyTrack, Moment, forget_still};

/// Keys that have been copied.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct KeyClipboard {
    /// The keys, with what each one belongs to.
    keys: Vec<(KeyTrack, Keyframe)>,
    /// The materials of the part that they come from.
    materials: BTreeSet<usize>,
    /// Those of these materials of which the movement changes the same things.
    alike: Vec<usize>,
}

impl KeyClipboard {
    /// Copies the keys that are chosen in a movement of a part, `materials` being those of this part.
    #[must_use]
    pub fn copy(animation: &PieceAnimation, chosen: &KeySelection, materials: BTreeSet<usize>) -> Self {
        let keys = chosen.keys.iter().filter_map(|place| {
            let key = find_key(place.track.found_in(animation)?, place.moment.0)?;
            Some((place.track, *key))
        });
        let copied = Self {
            keys: keys.collect(),
            materials,
            alike: Vec::new(),
        };
        Self {
            alike: copied.alike(animation, &copied.materials),
            ..copied
        }
    }

    /// Whether nothing has been copied.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// The keys of the joints alone.
    #[must_use]
    pub(crate) fn of_joints(&self) -> Self {
        let is_joint = |track: &KeyTrack| matches!(track.property, KeyProperty::Joint { .. });
        let keys = self.keys.iter().filter(|(track, _)| is_joint(track));
        Self {
            keys: keys.copied().collect(),
            ..self.clone()
        }
    }

    /// The moment of the first key, if there is any.
    #[must_use]
    pub fn start(&self) -> Option<f32> {
        let frames = self.keys.iter().map(|(_, key)| key.frame);
        frames.min_by(f32::total_cmp)
    }

    /// The materials of a part of which a movement changes one of the things that the keys change.
    fn alike(&self, animation: &PieceAnimation, materials: &BTreeSet<usize>) -> Vec<usize> {
        let properties = self.keys.iter().filter_map(|(track, _)| match track.property {
            KeyProperty::Material { property, .. } => Some(property),
            KeyProperty::Joint { .. } => None,
        });
        let properties: BTreeSet<_> = properties.collect();
        let is_alike = |material: &usize| {
            let changes = animation.material(*material);
            changes.is_some_and(|changes| changes.properties().any(|own| properties.contains(&own)))
        };
        materials.iter().copied().filter(is_alike).collect()
    }

    /// What takes the keys of each joint and of each material in a movement of a part, those that this one does not
    /// have being left out.
    ///
    /// The keys of a single joint or material go to the one that the part gives them, when it is of the same kind.
    /// Those of materials that the part does not all have go to the materials at the same places among its own.
    /// When it has more or fewer of them, the places are those among the materials whose same things change.
    fn takers(&self, animation: &PieceAnimation, target: &KeyTarget) -> BTreeMap<KeyOwner, KeyOwner> {
        let owners = self.keys.iter().map(|(track, _)| track.property.owner());
        let owners: BTreeSet<_> = owners.collect();
        let has_all = owners.iter().all(|owner| match owner {
            KeyOwner::Joint(_) => true,
            KeyOwner::Material(material) => target.materials.contains(material),
        });
        let given = target.owner.filter(|_| owners.len() == 1);
        let (from, to): (Vec<_>, Vec<_>) = if self.materials.len() == target.materials.len() {
            let [from, to] = [&self.materials, &target.materials];
            (from.iter().copied().collect(), to.iter().copied().collect())
        } else {
            (self.alike.clone(), self.alike(animation, &target.materials))
        };
        let taker = |owner| match (owner, given) {
            (KeyOwner::Joint(_), Some(taker @ KeyOwner::Joint(_)))
            | (KeyOwner::Material(_), Some(taker @ KeyOwner::Material(_))) => Some(taker),
            (KeyOwner::Joint(joint), _) => (joint < target.joints).then_some(owner),
            (KeyOwner::Material(_), _) if has_all => Some(owner),
            (KeyOwner::Material(material), _) => {
                let place = from.iter().position(|own| *own == material)?;
                to.get(place).copied().map(KeyOwner::Material)
            }
        };
        let takers = owners.into_iter();
        takers.filter_map(|owner| Some((owner, taker(owner)?))).collect()
    }

    /// Puts the keys in a movement of a part so that the first one is at a moment, and tells which ones they are there.
    ///
    /// `placement` is how a texture of a material is placed when it does not move, from their positions: the keys of
    /// a texture that the material does not have are left out.
    pub fn paste(
        &self,
        animation: &mut PieceAnimation,
        moment: f32,
        target: &KeyTarget,
        placement: impl Fn(usize, usize) -> Option<TexturePlacement>,
    ) -> KeySelection {
        let first = self.start().unwrap_or_default();
        let takers = self.takers(animation, target);
        let mut pasted = KeySelection::default();
        for (track, key) in &self.keys {
            let taker = takers.get(&track.property.owner());
            let Some(property) = taker.and_then(|taker| track.property.of(*taker)) else {
                continue;
            };
            let track = KeyTrack { property, ..*track };
            if let KeyProperty::Material { material, property } = track.property
                && let MaterialProperty::Layer { layer, .. } = property
                && let Some(placement) = placement(material, layer)
            {
                animation.material_mut(material).layer_mut(layer, placement);
            }
            let Some(keys) = track.made_in(animation) else {
                continue;
            };
            let frame = key.frame - first + moment;
            drop_key(keys, frame);
            let next = keys.keys.partition_point(|other| other.frame < frame);
            keys.keys.insert(next, Keyframe { frame, ..*key });
            animation.length = animation.length.max(frame);
            pasted.keys.insert(KeyPlace {
                track,
                moment: Moment(frame),
            });
        }
        forget_still(animation, self.keys.iter().map(|(track, _)| *track));
        pasted
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::scene::LayerProperty;

    use super::*;
    use crate::movement::line_key;
    use crate::movement::testing::{coloured, sliding};

    /// A part of some joints and materials, one of them taking the keys of a single one.
    fn part<const MATERIALS: usize>(owner: Option<KeyOwner>, materials: [usize; MATERIALS]) -> KeyTarget {
        KeyTarget {
            owner,
            joints: 5,
            materials: materials.into(),
        }
    }

    #[test]
    fn keys_go_to_another_moment_and_to_another_joint() {
        let mut animation = sliding();
        let chosen = KeySelection::of(&animation, |key| key.moment >= Moment(5.0));
        let copied = KeyClipboard::copy(&animation, &chosen, BTreeSet::new());
        assert_eq!(copied.start(), Some(5.0));
        let fourth = part(Some(KeyOwner::Joint(4)), []);
        let pasted = copied.paste(&mut animation, 8.0, &fourth, |_, _| None);
        assert_eq!(pasted.keys.len(), 2);
        assert_eq!(animation.length, 13.0);
        let values = animation.joints[&4].translation.axes[0].keys.iter();
        assert_eq!(
            values.map(|key| (key.frame, key.value)).collect::<Vec<_>>(),
            [(8.0, 4.0), (13.0, 2.0)]
        );
        copied.paste(&mut animation, 10.0, &part(None, []), |_, _| None);
        let values = animation.joints[&1].translation.axes[0].keys.iter();
        let values: Vec<_> = values.map(|key| (key.frame, key.value)).collect();
        assert_eq!(values, [(0.0, 0.0), (5.0, 4.0), (10.0, 4.0), (15.0, 2.0)]);
        // A part without this joint takes nothing.
        let before = animation.clone();
        let pasted = copied.paste(&mut animation, 20.0, &KeyTarget::default(), |_, _| None);
        assert!(pasted.keys.is_empty() && animation == before);
    }

    #[test]
    fn the_keys_of_several_materials_go_to_those_at_the_same_places_of_another_part() {
        let mut animation = coloured();
        animation.materials[0].material = 3;
        animation.material_mut(6).transparency.keys = vec![line_key(5.0, 0.5)];
        let copy = |animation: &PieceAnimation| {
            let chosen = KeySelection::of(animation, |key| key.moment == Moment(5.0));
            KeyClipboard::copy(animation, &chosen, [3, 4, 6].into())
        };
        let copied = copy(&animation);
        // The materials that take the keys, some of the part having other ones at the start.
        let paste = |copied: &KeyClipboard, coloured: &[usize], target: &KeyTarget| {
            let mut other = PieceAnimation::default();
            for material in coloured {
                let colour = &mut other.material_mut(*material).diffuse;
                colour.channels.axes[0].keys = vec![line_key(0.0, 1.0)];
            }
            let pasted = copied.paste(&mut other, 5.0, target, |_, _| None);
            let owners = pasted.keys.iter().map(|key| key.track.property.owner());
            owners.collect::<BTreeSet<_>>()
        };
        let materials = |materials: &[usize]| materials.iter().copied().map(KeyOwner::Material).collect();
        // What is chosen takes the keys of a single material alone.
        let chosen = Some(KeyOwner::Material(21));
        let same = part(chosen, [20, 21, 22]);
        assert_eq!(paste(&copied, &[], &same), materials(&[20, 22]));
        assert_eq!(paste(&copied, &[], &part(None, [1, 3, 5, 6])), materials(&[3, 6]));
        let more = part(None, [20, 21, 22, 23]);
        assert_eq!(paste(&copied, &[21, 23], &more), materials(&[21, 23]));
        assert_eq!(paste(&copied, &[21, 30], &more), materials(&[21]));
        assert_eq!(paste(&copied, &[], &more), materials(&[]));
        animation.materials.pop();
        let single = copy(&animation);
        assert_eq!(paste(&single, &[], &same), materials(&[21]));
        assert_eq!(paste(&single, &[], &part(None, [20, 21, 22])), materials(&[20]));
    }

    #[test]
    fn the_keys_of_a_material_go_to_another_one_that_has_the_texture() {
        let mut animation = coloured();
        let layer = animation
            .material_mut(0)
            .layer_mut(1, TexturePlacement::default());
        layer.amount.keys = vec![line_key(0.0, 0.5)];
        let all = KeySelection::of(&animation, |_| true);
        let copied = KeyClipboard::copy(&animation, &all, [0].into());
        let has_texture = |material, _| (material == 2).then(TexturePlacement::default);
        let taken_by = |owner| part(Some(owner), [0, 2, 3]);
        let second = taken_by(KeyOwner::Material(2));
        let pasted = copied.paste(&mut animation, 2.0, &second, has_texture);
        assert_eq!(pasted.keys.len(), 10);
        let amount = MaterialProperty::Layer {
            layer: 1,
            property: LayerProperty::Amount,
        };
        let properties = |animation: &PieceAnimation, material| {
            let animation = animation.material(material).expect("some keys");
            animation.properties().collect::<Vec<_>>()
        };
        assert_eq!(properties(&animation, 2), [MaterialProperty::Diffuse, amount]);
        let third = taken_by(KeyOwner::Material(3));
        let pasted = copied.paste(&mut animation, 2.0, &third, has_texture);
        assert_eq!(pasted.keys.len(), 9);
        assert_eq!(properties(&animation, 3), [MaterialProperty::Diffuse]);
        // Nothing of a material goes to a joint.
        let joint = taken_by(KeyOwner::Joint(3));
        let pasted = copied.paste(&mut animation, 4.0, &joint, |_, _| None);
        assert!(animation.joints.is_empty() && pasted.keys.len() == 10);
    }
}
