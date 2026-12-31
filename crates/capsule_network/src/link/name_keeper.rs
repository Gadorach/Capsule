use super::public_names::PublicNames;
use super::server_line::ServerLine;

/// Who keeps the names of the players.
#[derive(Debug)]
pub enum NameKeeper {
    /// A directory that everybody uses, which also tells where the computers are.
    Directory(PublicNames),
    /// A server that keeps the ranking and the tournaments too.
    Server(Box<ServerLine>),
}
