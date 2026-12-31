use serde::Deserialize;

use crate::definition::borg::MeetingPlace;

/// What the list of the disc does not tell about the way a borg becomes one with others.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FusionBinding {
    /// Whether it moves the borg they become.
    pub leads: bool,
    /// Where it goes to meet the other one.
    pub place: MeetingPlace,
}
