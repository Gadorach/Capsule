use std::collections::BTreeSet;

use capsule_model::scene::PieceAnimation;

use super::{KeyPlace, KeyProperty, KeyTrack, Moment};

/// The keys the player has chosen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KeySelection {
    /// The keys.
    pub keys: BTreeSet<KeyPlace>,
}

impl KeySelection {
    /// Every key of a movement that `wants` keeps.
    #[must_use]
    pub fn of(animation: &PieceAnimation, wants: impl Fn(&KeyPlace) -> bool) -> Self {
        let keys = KeyTrack::all(animation).flat_map(|track| {
            let keys = track.found_in(animation).into_iter();
            keys.flat_map(|found| &found.keys).map(move |key| KeyPlace {
                track,
                moment: Moment(key.frame),
            })
        });
        Self {
            keys: keys.filter(|key| wants(key)).collect(),
        }
    }

    /// The keys that something has at a frame of a movement.
    #[must_use]
    pub fn at(animation: &PieceAnimation, property: KeyProperty, frame: f32) -> Self {
        Self::of(animation, |key| {
            key.track.property == property && key.moment.is_at(frame)
        })
    }

    /// Whether every key of a list is chosen.
    #[must_use]
    pub fn has_all(&self, keys: &Self) -> bool {
        self.keys.is_superset(&keys.keys)
    }

    /// What the chosen keys change, with each moment at which they do.
    #[must_use]
    pub fn changes(&self) -> BTreeSet<(KeyProperty, Moment)> {
        let keys = self.keys.iter();
        keys.map(|key| (key.track.property, key.moment)).collect()
    }

    /// Follows what the keys change, those of what is not there any more being left.
    pub(crate) fn follow(&mut self, change: impl Fn(KeyProperty) -> Option<KeyProperty>) {
        let keys = std::mem::take(&mut self.keys).into_iter();
        let followed = keys.filter_map(|key| {
            let property = change(key.track.property)?;
            let track = KeyTrack {
                property,
                ..key.track
            };
            Some(KeyPlace { track, ..key })
        });
        self.keys = followed.collect();
    }

    /// Chooses the keys of a list with the others, or leaves them when they all were chosen.
    pub fn toggle(&mut self, keys: &Self) {
        if self.has_all(keys) {
            self.keys.retain(|key| !keys.keys.contains(key));
        } else {
            self.keys.extend(&keys.keys);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::testing::{coloured, sliding};

    #[test]
    fn keys_are_chosen_and_left_together() {
        let animation = sliding();
        let all = KeySelection::of(&animation, |_| true);
        assert_eq!(all.keys.len(), 3);
        let first = KeySelection::of(&animation, |key| key.moment == Moment(0.0));
        let mut chosen = KeySelection::default();
        chosen.toggle(&all);
        assert!(chosen.has_all(&first));
        chosen.toggle(&first);
        assert_eq!(chosen.keys.len(), 2);
        chosen.toggle(&all);
        assert_eq!(chosen, all);
    }

    #[test]
    fn the_numbers_of_a_colour_change_together() {
        let animation = coloured();
        let keys = KeySelection::of(&animation, |key| key.moment.0 > 0.0);
        assert_eq!(keys.keys.len(), 6);
        let moments = keys.changes().into_iter().map(|(_, moment)| moment);
        assert_eq!(moments.collect::<Vec<_>>(), [Moment(5.0), Moment(10.0)]);
    }
}
