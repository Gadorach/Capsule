use serde::Serialize;

/// A key among those of a control, as a screen names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AskedKey {
    /// The device it is on.
    pub device: String,
    /// What it does.
    pub control: String,
    /// Its position among the keys that do the same thing, one more being added after the last one.
    pub place: usize,
}
