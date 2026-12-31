use capsule_network::service::{ContestOutcome, ContestReport};

/// How a contest ends, the players being named by their ranks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Judgement {
    /// One of them has won.
    Won(usize),
    /// Nobody has.
    Drawn,
    /// Nobody knows, or the two players do not agree.
    Void,
}

/// What a report makes of a contest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Claim {
    /// A player admits that they have not won, which is always believed.
    Admitted(usize),
    /// A player tells that they have won, which the other one has to confirm.
    Asked(usize),
    /// A player tells that the other one has gone, which means nothing once both tell it.
    Alone(usize),
    /// Nobody has won.
    Drawn,
    /// Nothing can be told.
    Unknown,
}

impl Judgement {
    /// Judges a contest from what each player tells, a silent one having told nothing in time.
    ///
    /// Each computer can lie: whoever tells that they have lost is believed, and whoever tells that they have won is as long as the other one does not tell anything else.
    #[must_use]
    pub fn of(reports: [Option<ContestReport>; 2]) -> Self {
        let claims = [claim(0, reports[0]), claim(1, reports[1])];
        match claims {
            // Both have left, or both think they have lost.
            [Some(Claim::Admitted(first)), Some(Claim::Admitted(second))] if first != second => Self::Void,
            [Some(Claim::Admitted(winner)), _] | [_, Some(Claim::Admitted(winner))] => Self::Won(winner),
            [Some(Claim::Asked(winner) | Claim::Alone(winner)), None]
            | [None, Some(Claim::Asked(winner) | Claim::Alone(winner))] => Self::Won(winner),
            [Some(Claim::Drawn), None | Some(Claim::Drawn | Claim::Alone(_))]
            | [None | Some(Claim::Alone(_)), Some(Claim::Drawn)] => Self::Drawn,
            _ => Self::Void,
        }
    }

    /// The outcome for one of the players.
    #[must_use]
    pub const fn outcome(self, player: usize) -> ContestOutcome {
        match self {
            Self::Won(winner) if winner == player => ContestOutcome::Won,
            Self::Won(_) => ContestOutcome::Lost,
            Self::Drawn => ContestOutcome::Drawn,
            Self::Void => ContestOutcome::Void,
        }
    }
}

fn claim(player: usize, report: Option<ContestReport>) -> Option<Claim> {
    Some(match report? {
        ContestReport::Won => Claim::Asked(player),
        ContestReport::Lost | ContestReport::GivenUp => Claim::Admitted(1 - player),
        ContestReport::Alone => Claim::Alone(player),
        ContestReport::Drawn => Claim::Drawn,
        ContestReport::Broken => Claim::Unknown,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_contest_is_judged_from_what_both_players_tell() {
        use ContestReport::{Alone, Broken, Drawn, GivenUp, Lost, Won};
        let cases = [
            ([Some(Won), Some(Lost)], Judgement::Won(0)),
            ([Some(Lost), Some(Won)], Judgement::Won(1)),
            ([Some(Drawn), Some(Drawn)], Judgement::Drawn),
            // One of them leaves, whether they tell it or not.
            ([Some(GivenUp), Some(Alone)], Judgement::Won(1)),
            ([Some(Alone), None], Judgement::Won(0)),
            ([None, Some(Won)], Judgement::Won(1)),
            ([None, Some(Lost)], Judgement::Won(0)),
            ([Some(Drawn), None], Judgement::Drawn),
            // Whoever leaves once they have won has won.
            ([Some(Lost), Some(Alone)], Judgement::Won(1)),
            // They do not agree.
            ([Some(Won), Some(Won)], Judgement::Void),
            ([Some(Won), Some(Drawn)], Judgement::Void),
            ([Some(Won), Some(Alone)], Judgement::Void),
            ([Some(Lost), Some(Lost)], Judgement::Void),
            ([Some(GivenUp), Some(GivenUp)], Judgement::Void),
            // The network between them is lost.
            ([Some(Alone), Some(Alone)], Judgement::Void),
            ([Some(Broken), Some(Won)], Judgement::Void),
            ([Some(Broken), None], Judgement::Void),
            ([None, None], Judgement::Void),
        ];
        for (reports, judgement) in cases {
            assert_eq!(Judgement::of(reports), judgement, "{reports:?}");
            let turned = match judgement {
                Judgement::Won(winner) => Judgement::Won(1 - winner),
                judgement => judgement,
            };
            assert_eq!(Judgement::of([reports[1], reports[0]]), turned, "{reports:?}");
        }
        assert_eq!(Judgement::Won(1).outcome(1), ContestOutcome::Won);
        assert_eq!(Judgement::Won(1).outcome(0), ContestOutcome::Lost);
    }
}
