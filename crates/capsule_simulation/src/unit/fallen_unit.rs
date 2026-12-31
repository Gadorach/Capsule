use glam::Vec3;
use rhai::{Dynamic, FLOAT, Map};

/// A unit that has just been defeated, as the others see it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FallenUnit {
    /// Where its first joint is.
    pub(crate) place: Vec3,
    /// What the size of its borg is multiplied by.
    pub(crate) scale: f32,
}

impl From<FallenUnit> for Dynamic {
    fn from(fallen: FallenUnit) -> Self {
        Map::from([
            ("place".into(), Self::from(fallen.place)),
            ("scale".into(), Self::from_float(FLOAT::from(fallen.scale))),
        ])
        .into()
    }
}
