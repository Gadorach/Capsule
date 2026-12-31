pub(super) fn sequence_name(kind: &str, position: usize) -> String {
    format!("{kind}_{position}")
}

pub(super) fn swing_name(number: usize) -> String {
    format!("swing_{number}")
}

/// What joins the names of the swings something has at the same time.
const TOGETHER: &str = "+";

/// Name of the swing that has the volumes of others, by their names.
pub(super) fn joined_swing_name(names: &[String]) -> String {
    names.join(TOGETHER)
}

/// Names of the swings another one has the volumes of, which is only its own when it is alone.
pub(super) fn joined_swings(name: &str) -> impl Iterator<Item = &str> {
    name.split(TOGETHER)
}

/// Name of a swing every borg can start.
pub(super) fn common_swing_name(number: usize) -> String {
    format!("common_swing_{number}")
}

pub(super) fn strike_name(number: u16) -> String {
    format!("strike_{number}")
}

/// Name of what a swing every borg can start does.
pub(super) fn common_strike_name(number: u16) -> String {
    format!("common_strike_{number}")
}
