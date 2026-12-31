/// An entry of the list of the parts of a borg.
pub(super) struct PartEntry {
    pub(super) part: u8,
    pub(super) joint: u8,
    /// Number of what holds it, some of which are not drawn as parts.
    pub(super) holder: u8,
}
