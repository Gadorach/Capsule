use serde::{Deserialize, Serialize};

/// A number of an attack.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PlanNumber {
    /// That number.
    Exactly(f32),
    /// The number the borg gives under that name in `extra`.
    Named(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize)]
    struct Numbers {
        whole: PlanNumber,
        fraction: PlanNumber,
        name: PlanNumber,
    }

    #[test]
    fn a_number_is_given_or_named() {
        let numbers: Numbers = toml::from_str("whole = 7\nfraction = 0.5\nname = \"reload\"").unwrap();
        assert_eq!(numbers.whole, PlanNumber::Exactly(7.0));
        assert_eq!(numbers.fraction, PlanNumber::Exactly(0.5));
        assert_eq!(numbers.name, PlanNumber::Named("reload".to_owned()));
    }
}
