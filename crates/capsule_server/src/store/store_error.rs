/// What the server remembers cannot be read or written.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// The file cannot be opened.
    #[error("the players cannot be opened")]
    Unopened(#[from] redb::DatabaseError),
    /// Nothing can be read or written at once.
    #[error("the players cannot be read or written")]
    Transaction(#[from] Box<redb::TransactionError>),
    /// A part of the file cannot be used.
    #[error("a part of the players cannot be used")]
    Table(#[from] redb::TableError),
    /// Something cannot be read or written.
    #[error("something of the players cannot be read or written")]
    Storage(#[from] redb::StorageError),
    /// What is written is not kept.
    #[error("what is written of the players is not kept")]
    Commit(#[from] redb::CommitError),
    /// Something that is kept is not what the server writes.
    #[error("something that is kept of the players is not valid")]
    Content(#[from] serde_json::Error),
}
