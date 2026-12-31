use std::collections::BTreeMap;
use std::fmt;

use crc32fast::Hasher;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::animation::{JointChannel, JointTracks, Track};
use crate::mesh::Mesh;
use crate::scene::{LayerProperty, MaterialAnimation, MaterialProperty};
use crate::skeleton::Joint;

/// Base of the numbers of a fingerprint once it is written.
const BASE: u32 = 16;

/// What tells a surface, some joints or a movement from others, without telling anything of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Fingerprint(pub u32);

/// The text is not a fingerprint.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{text}` is not a fingerprint")]
pub struct InvalidFingerprint {
    /// The rejected text.
    pub text: String,
}

impl Fingerprint {
    /// The one of a surface.
    #[must_use]
    pub fn of(mesh: &Mesh) -> Self {
        let mut hasher = Hasher::new();
        for vertex in &mesh.vertices {
            add_numbers(&mut hasher, vertex.position.to_array());
        }
        for corner in &mesh.indices {
            hasher.update(&corner.to_le_bytes());
        }
        Self(hasher.finalize())
    }

    /// The one of the joints of a part: how they follow one another, and where they are at rest.
    #[must_use]
    pub fn of_joints(joints: &[Joint]) -> Self {
        let mut hasher = Hasher::new();
        for joint in joints {
            add_count(&mut hasher, joint.parent.map_or(0, |parent| parent + 1));
            for vector in [joint.translation, joint.rotation, joint.scale] {
                add_numbers(&mut hasher, vector.to_array());
            }
        }
        Self(hasher.finalize())
    }

    /// The one of what a movement does to the joints.
    #[must_use]
    pub fn of_tracks(tracks: &BTreeMap<usize, JointTracks>) -> Self {
        let mut hasher = Hasher::new();
        for (joint, tracks) in tracks {
            add_count(&mut hasher, *joint);
            for track in JointChannel::all().map(|channel| channel.track(tracks)) {
                add_track(&mut hasher, track);
            }
        }
        Self(hasher.finalize())
    }

    /// The one of what a movement does to the materials.
    #[must_use]
    pub fn of_materials(materials: &[MaterialAnimation]) -> Self {
        let mut hasher = Hasher::new();
        for animation in materials {
            add_count(&mut hasher, animation.material);
            add_count(&mut hasher, animation.layers.len());
            for layer in &animation.layers {
                add_count(&mut hasher, layer.layer);
                for track in LayerProperty::ALL
                    .into_iter()
                    .flat_map(|property| property.tracks(layer))
                {
                    add_track(&mut hasher, track);
                }
            }
            for track in MaterialProperty::OWN
                .into_iter()
                .flat_map(|property| property.tracks(animation))
            {
                add_track(&mut hasher, track);
            }
        }
        Self(hasher.finalize())
    }
}

fn add_track(hasher: &mut Hasher, track: &Track) {
    add_count(hasher, track.keys.len());
    for key in &track.keys {
        add_numbers(hasher, [key.frame, key.value]);
    }
}

fn add_count(hasher: &mut Hasher, count: usize) {
    hasher.update(&u64::try_from(count).unwrap_or(u64::MAX).to_le_bytes());
}

fn add_numbers<const COUNT: usize>(hasher: &mut Hasher, numbers: [f32; COUNT]) {
    for number in numbers {
        hasher.update(&number.to_bits().to_le_bytes());
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:08x}", self.0)
    }
}

impl From<Fingerprint> for String {
    fn from(fingerprint: Fingerprint) -> Self {
        fingerprint.to_string()
    }
}

impl TryFrom<String> for Fingerprint {
    type Error = InvalidFingerprint;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let number = u32::from_str_radix(&text, BASE).map(Self);
        number.map_err(|_| InvalidFingerprint { text })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_triangles_have_another_fingerprint() {
        let mesh = |indices: &[u32]| Mesh {
            indices: indices.to_vec(),
            ..Mesh::default()
        };
        let first = Fingerprint::of(&mesh(&[0, 1, 2]));
        assert_eq!(first, Fingerprint::of(&mesh(&[0, 1, 2])));
        assert_ne!(first, Fingerprint::of(&mesh(&[0, 2, 1])));
        assert_ne!(first, Fingerprint::of(&Mesh::default()));
    }

    #[test]
    fn a_fingerprint_is_read_as_it_is_written() {
        let text = String::from(Fingerprint(0x00ab_12f0));
        assert_eq!(text, "00ab12f0");
        assert_eq!(Fingerprint::try_from(text), Ok(Fingerprint(0x00ab_12f0)));
        assert!(Fingerprint::try_from("none".to_owned()).is_err());
    }
}
