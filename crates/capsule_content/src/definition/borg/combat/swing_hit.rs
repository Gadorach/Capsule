use serde::{Deserialize, Serialize};

use super::{SwingSpan, Volume};

/// A volume that strikes for a while.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwingHit {
    /// What it does, by its name in the borg.
    pub strike: String,
    /// How long it strikes.
    // Read before the volume, whose shape refuses the keys it does not know.
    #[serde(flatten)]
    pub span: SwingSpan,
    /// Where it is.
    #[serde(flatten)]
    pub volume: Volume,
    /// Whether it strikes nothing but units, and even those that nothing can strike for now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strikes_only_units: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_is_read_with_its_time() {
        let hit: SwingHit = toml::from_str(
            r#"
            strike = "blow"
            joint = 3
            shape = "sphere"
            radius = 50.0
            starts_at = 4
            ends_at = 9
            "#,
        )
        .expect("a valid volume");
        assert_eq!((hit.span.starts_at, hit.span.ends_at), (4, Some(9)));
        let written = toml::to_string(&hit).expect("a volume that can be written");
        assert_eq!(toml::from_str::<SwingHit>(&written).as_ref(), Ok(&hit));
    }
}
