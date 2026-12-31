use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{KeyShift, TrackEditError};
use crate::animation::{Keyframe, Track};

/// What has been changed in a track.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TrackEdit {
    /// The keys of the file that have changed, by their positions.
    pub changed: BTreeMap<u32, KeyShift>,
    /// The keys of the file that are taken away, by their positions.
    pub removed: BTreeSet<u32>,
    /// The keys that are added.
    pub added: Vec<Keyframe>,
}

impl TrackEdit {
    /// What goes from a track to another one.
    ///
    /// A key is the one that was at its moment, or else one that has gone with the same value.
    #[must_use]
    pub fn between(old: &Track, new: &Track) -> Self {
        let mut edit = Self::default();
        if old == new {
            return edit;
        }
        let mut left: BTreeMap<u32, &Keyframe> = (0..).zip(&old.keys).collect();
        let mut keep = |new: &Keyframe, is_same: &dyn Fn(&Keyframe) -> bool| {
            let found = left.iter().find(|(_, old)| is_same(old));
            let Some((position, old)) = found.map(|(position, old)| (*position, *old)) else {
                return false;
            };
            left.remove(&position);
            if old != new {
                edit.changed.insert(position, KeyShift::between(old, new));
            }
            true
        };
        let apart: Vec<_> = new
            .keys
            .iter()
            .filter(|new| !keep(new, &|old| old.frame == new.frame))
            .collect();
        let added: Vec<_> = apart
            .into_iter()
            .filter(|new| !keep(new, &|old| old.value == new.value && old.arriving == new.arriving))
            .copied()
            .collect();
        edit.removed = left.into_keys().collect();
        edit.added = added;
        edit
    }

    /// Whether it changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }

    /// The track once it is changed.
    ///
    /// # Errors
    /// Fails when a key that it changes does not exist.
    pub fn apply(&self, track: &Track) -> Result<Track, TrackEditError> {
        let named = self.changed.keys().chain(&self.removed);
        if let Some(key) = named.copied().find(|key| *key as usize >= track.keys.len()) {
            return Err(TrackEditError::MissingKey { key });
        }
        let kept = (0..)
            .zip(&track.keys)
            .filter(|(position, _)| !self.removed.contains(position));
        let kept = kept.map(|(position, key)| {
            let shift = self.changed.get(&position);
            shift.map_or(*key, |shift| shift.apply(key))
        });
        let mut keys: Vec<_> = kept.chain(self.added.iter().copied()).collect();
        keys.sort_by(|first, second| first.frame.total_cmp(&second.frame));
        Ok(Track { keys })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::Interpolation;

    fn track(keys: &[(f32, f32)]) -> Track {
        let keys = keys.iter().map(|(frame, value)| Keyframe {
            frame: *frame,
            value: *value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Linear,
        });
        Track { keys: keys.collect() }
    }

    fn round_trip(old: &Track, new: &Track) -> TrackEdit {
        let edit = TrackEdit::between(old, new);
        assert_eq!(edit.apply(old).as_ref(), Ok(new));
        edit
    }

    #[test]
    fn only_the_keys_that_change_are_kept() {
        let old = track(&[(0.0, 1.0), (5.0, 2.0), (10.0, 3.0)]);
        assert!(round_trip(&old, &old).is_none());
        let edit = round_trip(&old, &track(&[(0.0, 1.0), (5.0, 4.0), (8.0, 3.0), (9.0, 7.0)]));
        assert_eq!(edit.changed.keys().copied().collect::<Vec<_>>(), [1, 2]);
        assert_eq!((edit.changed[&2].frame, edit.changed[&2].value), (-2.0, 0.0));
        assert_eq!((edit.added.len(), edit.removed.len()), (1, 0));
        let edit = round_trip(&old, &track(&[(5.0, 2.0)]));
        assert_eq!(edit.removed, [0, 2].into());
        round_trip(&Track::default(), &old);
        round_trip(&old, &Track::default());
    }

    #[test]
    fn a_key_that_is_not_there_is_refused() {
        let edit = TrackEdit {
            removed: [4].into(),
            ..TrackEdit::default()
        };
        assert_eq!(
            edit.apply(&track(&[])),
            Err(TrackEditError::MissingKey { key: 4 })
        );
    }
}
