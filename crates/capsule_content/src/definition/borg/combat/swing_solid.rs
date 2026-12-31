use serde::{Deserialize, Serialize};

use super::{SwingSpan, Volume};

/// A volume of a swing that is solid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwingSolid {
    /// How long it is there.
    // Read before the volume, whose shape refuses the keys it does not know.
    #[serde(flatten)]
    pub span: SwingSpan,
    /// Where it is.
    #[serde(flatten)]
    pub volume: Volume,
    /// Whether it pushes what is solid too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pushes: bool,
    /// Whether the units can stand on it, where it is flat and faces up.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub carries: bool,
    /// Whether the walls and what stands on the stage keep it out.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_kept_out: bool,
    /// Whether it is the foot by which something that has been shot stands on what can carry it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stands: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_solid_volume_is_read_with_its_time() {
        let solid: SwingSolid = toml::from_str(
            r#"
            shape = "sphere"
            radius = 50.0
            starts_at = 4
            ends_at = 9
            pushes = true
            "#,
        )
        .expect("a valid volume");
        assert_eq!((solid.span.starts_at, solid.span.ends_at), (4, Some(9)));
        let written = toml::to_string(&solid).expect("a volume that can be written");
        assert_eq!(toml::from_str::<SwingSolid>(&written).as_ref(), Ok(&solid));
    }
}
