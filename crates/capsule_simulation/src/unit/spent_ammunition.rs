use capsule_content::definition::borg::BorgDefinition;

/// What separates the button of an attack from how it is done, in a role.
const ROLE_SEPARATOR: char = '_';

/// What follows the button in the role of an attack that waits for its charge.
const CHARGED: &str = "charged";

/// The name of the ammunition that the button of an attack spends, whatever the attack shoots.
///
/// The role of an attack is the name of its button, followed by how it is done.
/// A charged attack has none, as its charge pays for it.
pub(super) fn spent_ammunition<'a>(borg: &'a BorgDefinition, role: &str) -> Option<&'a str> {
    let buttons = borg.ammunition.keys().map(String::as_str);
    let pressed = buttons.filter_map(|button| Some((button, manner(role, button)?)));
    let (button, manner) = pressed.max_by_key(|(button, _)| button.len())?;
    (manner.split(ROLE_SEPARATOR).next() != Some(CHARGED)).then_some(button)
}

/// How an attack is done, or nothing when it is the attack of another button.
fn manner<'a>(role: &'a str, button: &str) -> Option<&'a str> {
    let manner = role.strip_prefix(button)?;
    if manner.is_empty() {
        Some(manner)
    } else {
        manner.strip_prefix(ROLE_SEPARATOR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit::still_borg::STILL_BORG;

    const MACHINE: &str = r#"
        [ammunition]
        shot = { initial = 4, maximum = 4, reload = "when_empty", reload_ticks = 60 }
        special = { initial = 2, maximum = 2, reload = "when_empty", reload_ticks = 60 }
        [projectiles]
        flames = {}
        [plans.special]
        stages = [{ start = { fires = "flames" } }]
    "#;

    fn machine() -> BorgDefinition {
        toml::from_str(&[STILL_BORG, MACHINE].concat()).unwrap()
    }

    #[test]
    fn an_attack_has_the_ammunition_of_its_button() {
        let borg = machine();
        assert_eq!(spent_ammunition(&borg, "shot"), Some("shot"));
        assert_eq!(spent_ammunition(&borg, "shot_moving"), Some("shot"));
        assert_eq!(spent_ammunition(&borg, "special_in_air"), Some("special"));
        assert_eq!(spent_ammunition(&borg, "near_in_step"), None);
        assert_eq!(spent_ammunition(&borg, "shots"), None);
    }

    #[test]
    fn what_an_attack_shoots_does_not_count() {
        assert_eq!(spent_ammunition(&machine(), "special"), Some("special"));
    }

    #[test]
    fn a_charged_attack_has_no_ammunition() {
        let borg = machine();
        assert_eq!(spent_ammunition(&borg, "shot_charged"), None);
        assert_eq!(spent_ammunition(&borg, "special_charged_in_air"), None);
    }
}
