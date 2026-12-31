use serde::{Deserialize, Serialize};

use super::{AroundView, FrontView, PathSubject};

/// What a camera does to show something.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "way", rename_all = "snake_case", deny_unknown_fields)]
pub enum PathWay {
    /// It stays where it is.
    Stay {},
    /// It turns towards something.
    Turn {
        /// What it turns to.
        subject: PathSubject,
    },
    /// It comes as near what it looks at as who asks for it wants.
    Approach {},
    /// It goes back to where it was at first.
    GoBack {},
    /// It goes where it would be behind its unit.
    Rejoin {},
    /// It stays in front of something.
    Front(FrontView),
    /// It turns around something.
    Around(AroundView),
}
