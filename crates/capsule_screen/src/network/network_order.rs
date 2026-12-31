use super::Secret;

/// What a screen asks for the player to be online and to play with others, who go by their names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetworkOrder {
    /// Use an account from now on.
    SignIn {
        /// Its name.
        name: String,
        /// Its password.
        password: Secret,
        /// Whether it has to be made.
        is_new: bool,
    },
    /// Go online now with the account of this computer, whatever has gone wrong before.
    Connect,
    /// Forget the account on this computer.
    SignOut,
    /// Ask somebody to be a friend, or agree to it.
    Befriend(String),
    /// Stop being the friend of somebody, or refuse it.
    Unfriend(String),
    /// Ask a friend to come into the party.
    Invite(String),
    /// Do not go into the party of a friend who has asked for it.
    Decline(String),
    /// Go into the party of a friend.
    Join(String),
    /// Show a value to the others of the party and to those of every party the player comes into, written as JSON.
    TellParty(String),
    /// Let everybody come into the party or only the friends of those who are there, which only the first one of it can ask.
    ShowParty(bool),
    /// Ask the server which parties everybody may come into.
    AskParties,
    /// Go into one of these parties, by the identifier that the server has told.
    EnterParty(String),
    /// Send somebody away from the party, which only the first one of it can ask.
    Expel(String),
    /// Leave the party.
    LeaveParty,
    /// Play with everybody who is in the party, which only the first one of it can ask.
    Start,
    /// Come into the game that the party plays as soon as there is a place, or do not want to any more.
    JoinGame(bool),
    /// Look for somebody to play a ranked battle with.
    Seek,
    /// Do not look for anybody any more.
    StopSeeking,
    /// Enter a tournament.
    Enter(String),
    /// Leave a tournament, which is lost once it has started.
    Withdraw(String),
    /// Ask who the best players are.
    Rank,
    /// Tell which controller has won the battle that counts for the server, or that none has.
    TellWinner(Option<usize>),
    /// Forget what the last battle has changed.
    ForgetVerdict,
    /// Forget why the last thing that was asked could not be done.
    Forget,
}
