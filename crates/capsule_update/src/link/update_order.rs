/// What the player asks for the next release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateOrder {
    /// To have its files.
    Download,
    /// To put them where they belong.
    Place,
}
