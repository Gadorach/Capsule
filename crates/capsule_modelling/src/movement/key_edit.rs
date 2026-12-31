use std::collections::BTreeMap;

use capsule_model::animation::{Interpolation, Keyframe};
use capsule_model::scene::PieceAnimation;

use super::track_edit::{drop_key, find_key_mut, shape_keys};
use super::{KeyPlace, KeySelection, KeyTrack, Moment, forget_still};

/// Something done to the keys that are chosen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyEdit {
    /// Puts them at other moments, those that are there giving way.
    Move {
        /// How many frames later.
        frames: f32,
        /// What the time between them is multiplied by, from `pivot`.
        stretch: f32,
        /// The moment that does not change when they are only stretched.
        pivot: f32,
    },
    /// Takes them away.
    Delete,
    /// Changes how the values go from each of them to the next one.
    Interpolate(Interpolation),
    /// Makes their curves smooth.
    Smooth,
}

impl KeyEdit {
    /// Does it, and gives the keys that are chosen then.
    pub fn apply(self, animation: &mut PieceAnimation, chosen: &KeySelection) -> KeySelection {
        match self {
            Self::Move {
                frames,
                stretch,
                pivot,
            } => {
                let to = |moment: Moment| Moment((pivot + (moment.0 - pivot) * stretch + frames).max(0.0));
                move_keys(animation, chosen, to)
            }
            Self::Delete => {
                for place in &chosen.keys {
                    if let Some(track) = place.track.made_in(animation) {
                        drop_key(track, place.moment.0);
                    }
                }
                forget_still(animation, chosen.keys.iter().map(|place| place.track));
                KeySelection::default()
            }
            Self::Interpolate(interpolation) => {
                for place in flowing(chosen) {
                    let track = place.track.made_in(animation);
                    if let Some(key) = track.and_then(|track| find_key_mut(track, place.moment.0)) {
                        key.interpolation = interpolation;
                    }
                }
                chosen.clone()
            }
            Self::Smooth => {
                let mut tracks: BTreeMap<KeyTrack, Vec<Moment>> = BTreeMap::new();
                for place in flowing(chosen) {
                    tracks.entry(place.track).or_default().push(place.moment);
                }
                for (track, moments) in tracks {
                    if let Some(track) = track.made_in(animation) {
                        shape_keys(track, |key| moments.contains(&Moment(key.frame)));
                    }
                }
                chosen.clone()
            }
        }
    }
}

/// The chosen keys whose values can go from one to the next one.
fn flowing(chosen: &KeySelection) -> impl Iterator<Item = &KeyPlace> {
    chosen
        .keys
        .iter()
        .filter(|place| !place.track.property.has_steps())
}

fn move_keys(
    animation: &mut PieceAnimation,
    chosen: &KeySelection,
    to: impl Fn(Moment) -> Moment,
) -> KeySelection {
    // They all leave before any arrives, so that none takes the place of another one that leaves too.
    let taken: Vec<(KeyPlace, Keyframe)> = chosen
        .keys
        .iter()
        .filter_map(|place| {
            place.track.found_in(animation)?;
            let track = place.track.made_in(animation)?;
            Some((*place, drop_key(track, place.moment.0)?))
        })
        .collect();
    let mut moved = KeySelection::default();
    for (place, key) in taken {
        let place = KeyPlace {
            moment: to(place.moment),
            ..place
        };
        let frame = place.moment.0;
        let Some(track) = place.track.made_in(animation) else {
            continue;
        };
        drop_key(track, frame);
        let next = track.keys.partition_point(|other| other.frame < frame);
        track.keys.insert(next, Keyframe { frame, ..key });
        animation.length = animation.length.max(frame);
        moved.keys.insert(place);
    }
    moved
}

#[cfg(test)]
mod tests {
    use capsule_model::material::TexturePlacement;
    use capsule_model::scene::{LayerProperty, MaterialProperty};

    use super::*;
    use crate::movement::testing::{coloured, sliding};
    use crate::movement::{KeyProperty, line_key};

    fn keys(animation: &PieceAnimation) -> Vec<(f32, f32)> {
        let keys = animation.joints[&1].translation.axes[0].keys.iter();
        keys.map(|key| (key.frame, key.value)).collect()
    }

    fn shift(frames: f32) -> KeyEdit {
        KeyEdit::Move {
            frames,
            stretch: 1.0,
            pivot: 0.0,
        }
    }

    #[test]
    fn keys_that_move_take_the_place_of_the_others() {
        let mut animation = sliding();
        let last = KeySelection::of(&animation, |key| key.moment == Moment(10.0));
        let moved = shift(-5.0).apply(&mut animation, &last);
        assert_eq!(keys(&animation), [(0.0, 0.0), (5.0, 2.0)]);
        let all = KeySelection::of(&animation, |_| true);
        assert!(all.has_all(&moved));
        let moved = shift(5.0).apply(&mut animation, &all);
        assert_eq!(keys(&animation), [(5.0, 0.0), (10.0, 2.0)]);
        let stretch = KeyEdit::Move {
            frames: 0.0,
            stretch: 2.0,
            pivot: 5.0,
        };
        stretch.apply(&mut animation, &moved);
        assert_eq!(keys(&animation), [(5.0, 0.0), (15.0, 2.0)]);
        assert_eq!(animation.length, 15.0);
    }

    #[test]
    fn a_joint_without_keys_is_forgotten() {
        let mut animation = sliding();
        let all = KeySelection::of(&animation, |_| true);
        KeyEdit::Interpolate(Interpolation::Hold).apply(&mut animation, &all);
        assert_eq!(animation.joints[&1].translation.axes[0].sample(4.0), Some(0.0));
        assert_eq!(
            KeyEdit::Delete.apply(&mut animation, &all),
            KeySelection::default()
        );
        assert!(animation.joints.is_empty());
    }

    #[test]
    fn a_smooth_curve_goes_through_its_keys() {
        let mut animation = sliding();
        let all = KeySelection::of(&animation, |_| true);
        KeyEdit::Interpolate(Interpolation::Curve).apply(&mut animation, &all);
        KeyEdit::Smooth.apply(&mut animation, &all);
        let track = &animation.joints[&1].translation.axes[0];
        assert_eq!(track.sample(5.0), Some(4.0));
        assert!(track.sample(4.5).expect("a value") > 3.6);
    }

    #[test]
    fn the_keys_of_a_material_are_changed_as_those_of_a_joint() {
        let mut animation = coloured();
        let last = KeySelection::of(&animation, |key| key.moment == Moment(10.0));
        let moved = shift(4.0).apply(&mut animation, &last);
        assert_eq!((moved.keys.len(), animation.length), (3, 14.0));
        let red = |animation: &PieceAnimation, frame| {
            let diffuse = &animation.materials[0].diffuse;
            diffuse.channels.axes[1].sample(frame)
        };
        assert_eq!(red(&animation, 14.0), Some(0.0));
        let all = KeySelection::of(&animation, |_| true);
        KeyEdit::Interpolate(Interpolation::Hold).apply(&mut animation, &all);
        assert_eq!(red(&animation, 13.0), Some(1.0));
        KeyEdit::Delete.apply(&mut animation, &moved);
        assert_eq!(red(&animation, 14.0), Some(1.0));
        let all = KeySelection::of(&animation, |_| true);
        KeyEdit::Delete.apply(&mut animation, &all);
        assert!(animation.materials.is_empty());
    }

    #[test]
    fn an_image_never_goes_to_the_next_one_little_by_little() {
        let mut animation = coloured();
        let layer = animation
            .material_mut(0)
            .layer_mut(0, TexturePlacement::default());
        let hold = Keyframe {
            interpolation: Interpolation::Hold,
            ..line_key(0.0, 3.0)
        };
        layer.image.keys = vec![hold];
        let image = KeyProperty::Material {
            material: 0,
            property: MaterialProperty::Layer {
                layer: 0,
                property: LayerProperty::Image,
            },
        };
        let all = KeySelection::of(&animation, |_| true);
        assert!(all.keys.iter().any(|key| key.track.property == image));
        KeyEdit::Interpolate(Interpolation::Curve).apply(&mut animation, &all);
        KeyEdit::Smooth.apply(&mut animation, &all);
        assert_eq!(animation.materials[0].layers[0].image.keys, [hold]);
        let ways = animation.materials[0].diffuse.channels.axes[0].keys.iter();
        assert!(
            ways.map(|key| key.interpolation)
                .all(|way| way == Interpolation::Curve)
        );
    }
}
