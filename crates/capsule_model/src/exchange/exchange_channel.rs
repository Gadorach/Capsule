use super::ChannelKeys;

/// What a movement does to one node.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ExchangeChannel {
    /// The node.
    pub(crate) node: usize,
    /// What changes, and how.
    pub(crate) keys: ChannelKeys,
}
