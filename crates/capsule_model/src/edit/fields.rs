//! How the fields of the files are written, and which ones have to be.

use glam::Vec3;

pub(super) fn is_zero(value: &Vec3) -> bool {
    *value == Vec3::ZERO
}

pub(super) fn is_one(value: &Vec3) -> bool {
    *value == Vec3::ONE
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "the serialiser gives a reference"
)]
pub(super) const fn is_false(value: &bool) -> bool {
    !*value
}

/// Writes positions as texts, since a file has no other names.
pub(super) mod positions {
    use std::collections::BTreeMap;

    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub(in crate::edit) fn serialize<T: Serialize, S: Serializer>(
        entries: &BTreeMap<usize, T>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_map(
            entries
                .iter()
                .map(|(position, entry)| (position.to_string(), entry)),
        )
    }

    pub(in crate::edit) fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<usize, T>, D::Error> {
        let entries = BTreeMap::<String, T>::deserialize(deserializer)?;
        let entries = entries.into_iter().map(|(position, entry)| {
            let position = position.parse().map_err(D::Error::custom)?;
            Ok((position, entry))
        });
        entries.collect()
    }
}
