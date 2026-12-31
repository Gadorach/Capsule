use super::{AdapterReport, AdapterTrouble};

/// What is known of the adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterNews {
    /// What its controllers do.
    Report(AdapterReport),
    /// It cannot be read, or it is not there when there is no reason.
    Away(Option<AdapterTrouble>),
}
