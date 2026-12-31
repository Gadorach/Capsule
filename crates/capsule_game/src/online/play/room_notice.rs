use capsule_network::account::PlayerName;

/// What happens to the others while everybody plays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoomNotice {
    /// Somebody has come.
    Entered(PlayerName),
    /// Somebody has left.
    Left(PlayerName),
    /// This computer does not hear the others any more.
    Lost,
}
