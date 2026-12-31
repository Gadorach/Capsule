use capsule_network::fingerprint::Difference;
use capsule_network::link::{LinkEnd, LinkError};
use capsule_network::message::{Refusal, SignInRefusal};
use capsule_network::service::ServerRefusal;

use super::ReportedTrouble;
use crate::online::room::RoomEnd;

/// Why something the player asks for is not done.
#[derive(Debug)]
pub(super) enum DeskTrouble {
    /// There is no relay.
    NoRelay,
    /// Nobody can have this name.
    Name,
    /// No account can have this password.
    Password,
    /// The account cannot be used, or nobody answers.
    Link(LinkEnd),
    /// What the player has asked cannot be done.
    Refused(Refusal),
    /// The game of a party is not the same.
    OtherGame(Difference),
    /// The server does not do what the player asks.
    Server(ServerRefusal),
    /// The server is not there, without which nothing counts.
    ServerAway,
    /// The server has started again since a battle, which counts for nobody.
    Forgotten,
    /// Somebody has left the game before it starts.
    Cancelled,
    /// The game that the party played is over.
    Room(RoomEnd),
    /// This computer cannot do what it has to.
    Failed(anyhow::Error),
}

impl DeskTrouble {
    /// What is told to the screens, which have a text for each reason.
    pub(super) const fn report(&self) -> ReportedTrouble {
        let reason = match self {
            Self::NoRelay => "no_relay",
            Self::Name => "bad_name",
            Self::Password => "bad_password",
            Self::Link(end) => link_reason(end),
            Self::Refused(refusal) => refusal_reason(refusal),
            Self::OtherGame(difference) => difference_reason(difference),
            Self::Server(refusal) => server_reason(*refusal),
            Self::ServerAway => "server_away",
            Self::Forgotten => "forgotten",
            Self::Cancelled | Self::Room(RoomEnd::TooLate) => "cancelled",
            Self::Room(RoomEnd::Deserted) => "deserted",
            Self::Room(RoomEnd::StatesDiffer(_)) => "states_differ",
            Self::Room(RoomEnd::Failed(_)) | Self::Failed(_) => "failed",
        };
        ReportedTrouble { reason }
    }
}

const fn link_reason(end: &LinkEnd) -> &'static str {
    match end {
        LinkEnd::TurnedAway(refusal) => match refusal {
            SignInRefusal::UnknownAccount => "unknown_account",
            SignInRefusal::WrongPassword => "wrong_password",
            SignInRefusal::TakenName => "taken_name",
            SignInRefusal::UsedElsewhere => "used_elsewhere",
            SignInRefusal::Crowded => "crowded",
        },
        // The computer is on the Internet, and only the server is not there.
        LinkEnd::Unreachable(LinkError::Server(_)) => "server_away",
        LinkEnd::Unreachable(_) => "unreachable",
        LinkEnd::Lost(_) => "lost",
    }
}

const fn refusal_reason(refusal: &Refusal) -> &'static str {
    match refusal {
        Refusal::UnknownPlayer => "unknown_player",
        Refusal::OwnName => "own_name",
        Refusal::FullList => "full_list",
        Refusal::Offline => "offline",
        Refusal::NoAnswer => "no_answer",
        Refusal::GoneParty => "gone_party",
        Refusal::FullParty => "full_party",
        Refusal::Expelled => "expelled",
        Refusal::OtherGame(_) => "other_content",
    }
}

const fn server_reason(refusal: ServerRefusal) -> &'static str {
    match refusal {
        ServerRefusal::AlreadyPlaying => "already_playing",
        ServerRefusal::UnknownTournament => "unknown_tournament",
        ServerRefusal::ClosedTournament => "closed_tournament",
        ServerRefusal::FullTournament => "full_tournament",
        ServerRefusal::OtherGame => "other_tournament_game",
        ServerRefusal::Maintenance => "maintenance",
    }
}

const fn difference_reason(difference: &Difference) -> &'static str {
    match difference {
        Difference::Version => "other_version",
        Difference::Disc { .. } => "other_disc",
        Difference::Content => "other_content",
    }
}
