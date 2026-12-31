use serde::{Deserialize, Serialize};

/// What the unit shoots when a stage starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum StageShot {
    /// That projectile.
    One(String),
    /// The projectile of the weapon the sequence uses, by its number.
    ByWeapon(Vec<String>),
    /// Several projectiles at once.
    Together {
        /// Their names, the same one serving as many times as it is there.
        together: Vec<String>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Deserialize)]
    struct Shots {
        one: StageShot,
        arms: StageShot,
        salvo: StageShot,
    }

    #[test]
    fn a_shot_has_one_name_or_one_for_each_weapon_or_leaves_with_others() {
        let text = "
            one = 'shot'
            arms = ['right_arm', 'left_arm']
            salvo = { together = ['missile', 'missile'] }
        ";
        let shots: Shots = toml::from_str(text).unwrap();
        let together = vec!["missile".to_owned(); 2];
        assert_eq!(shots.salvo, StageShot::Together { together });
        assert_eq!(shots.one, StageShot::One("shot".to_owned()));
        assert_eq!(
            shots.arms,
            StageShot::ByWeapon(vec!["right_arm".to_owned(), "left_arm".to_owned()])
        );
    }
}
