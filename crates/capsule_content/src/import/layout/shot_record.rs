use serde::Deserialize;

/// Where the tables describe a shot, or a part of a borg.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub enum ShotRecord {
    /// The number of the shot.
    Alone(u32),
    /// The number of the shot, then the place it leaves from.
    Placed([u32; 2]),
}

impl Default for ShotRecord {
    fn default() -> Self {
        Self::Alone(0)
    }
}

impl ShotRecord {
    /// The number of the shot.
    #[must_use]
    pub const fn record(self) -> u32 {
        match self {
            Self::Alone(record) | Self::Placed([record, _]) => record,
        }
    }

    /// The place the shot leaves from.
    #[must_use]
    pub const fn place(self) -> u32 {
        match self {
            Self::Alone(_) => 0,
            Self::Placed([_, place]) => place,
        }
    }
}
