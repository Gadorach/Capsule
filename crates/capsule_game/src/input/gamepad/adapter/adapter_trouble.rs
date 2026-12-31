/// Why an adapter that is there cannot be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterTrouble {
    /// The system has no driver that lets programs read it.
    WithoutDriver,
    /// It cannot be opened, as when another program has it.
    Unavailable,
}
