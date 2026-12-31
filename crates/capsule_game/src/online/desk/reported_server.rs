use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use capsule_content::definition::common::LocalisedText;
use capsule_network::account::PlayerName;
use capsule_network::service::{
    BracketMatch, ContestKind, ContestOutcome, ContestRules, RankedPlayer, Standing, TournamentState,
    TournamentStep, Verdict,
};
use jiff::ZonedDateTime;
use serde::Serialize;

use super::{ServedPlayer, Summons};

/// What the screens know of the server that keeps the accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct ReportedServer {
    /// Whether it is there.
    pub(super) is_there: bool,
    /// Minutes before it closes for a while, which are none once it has, or nothing when it does not.
    pub(super) maintenance: Option<u64>,
    /// What the player has done: `rank`, which is nothing before the first battle, `points`, `wins`, `losses` and `draws`.
    pub(super) standing: Standing,
    /// The best players, or nothing before they are asked for.
    pub(super) ranking: Option<Vec<ReportedRank>>,
    /// The tournaments.
    pub(super) tournaments: Vec<ReportedTournament>,
    /// Whether the player looks for somebody to play a ranked battle with.
    pub(super) is_seeking: bool,
    /// The battle the player has to play.
    pub(super) contest: Option<ReportedContest>,
    /// What the last battle has changed, until the player has read it.
    pub(super) verdict: Option<ReportedVerdict>,
}

/// A line of the ranking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct ReportedRank {
    /// The name.
    name: String,
    /// What they have done, as for the player.
    standing: Standing,
}

/// What a battle that counts is for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct ReportedKind {
    /// `ranked` or `tournament`.
    kind: &'static str,
    /// The title of the tournament, in the language of the player.
    title: String,
    /// How many players are left in this round of the tournament.
    left: u32,
    /// What the winner of the tournament gets, in the language of the player.
    prize: Option<String>,
}

/// A battle that the player has to play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct ReportedContest {
    /// What it is for.
    about: ReportedKind,
    /// Whoever the player meets.
    opponent: String,
    /// The points of the other player.
    points: i32,
    /// Whether the player has gone where it starts.
    is_met: bool,
    /// Whether it is over, the server having still to tell what it has changed.
    is_over: bool,
}

/// What a battle has changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct ReportedVerdict {
    /// What it was for.
    about: ReportedKind,
    /// Whoever the player has met.
    opponent: String,
    /// `won`, `lost`, `drawn` or `void`.
    outcome: ContestOutcome,
    /// Points that the player has won.
    change: i32,
    /// What the player has from now on.
    points: i32,
}

/// A tournament.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct ReportedTournament {
    /// What the orders name it with.
    name: String,
    /// What the player reads, in their language.
    title: String,
    /// What its battles are played with: `energy`, `seconds` and `level`.
    rules: ContestRules,
    /// `open`, `playing` or `over`.
    step: &'static str,
    /// When it starts, or nothing when it does as soon as it is full.
    start: Option<ReportedMoment>,
    /// Most players.
    size: u32,
    /// Those who have entered.
    players: Vec<String>,
    /// Whether the player is one of them.
    is_in: bool,
    /// The matches of each round.
    rounds: Vec<Vec<ReportedMatch>>,
    /// What the winner gets, in the language of the player.
    prize: Option<String>,
    /// Whoever has won it.
    champion: Option<String>,
}

/// A match of a tournament.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct ReportedMatch {
    /// Both players, or nothing where one is not known yet or never comes.
    players: [Option<String>; 2],
    /// Which of the two goes on, once it is known.
    winner: Option<u8>,
}

/// A moment on the clock of the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(super) struct ReportedMoment {
    month: i8,
    day: i8,
    hour: i8,
    minute: i8,
    /// Whether it is during the day that goes on.
    is_today: bool,
}

/// What the report of a server is made in.
#[derive(Debug, Clone, Copy)]
pub(super) struct ReportedTongue<'a> {
    /// The languages of the player, the favourite one first.
    pub(super) languages: &'a [String],
}

impl ReportedServer {
    /// What the server has told the player.
    pub(super) fn new(served: &ServedPlayer, tongue: ReportedTongue<'_>) -> Self {
        let tournaments = served.tournaments.as_ref();
        let states = tournaments.map_or(&[] as &[_], |(states, _)| states);
        let age = tournaments.map_or(Duration::ZERO, |(_, told_at)| told_at.elapsed());
        let ranking = served.ranking.as_ref();
        Self {
            is_there: served.is_there,
            maintenance: served.minutes_left(Instant::now()),
            standing: served.standing,
            ranking: ranking.map(|players| players.iter().map(ReportedRank::new).collect()),
            tournaments: states
                .iter()
                .map(|state| ReportedTournament::new(state, age, tongue))
                .collect(),
            is_seeking: served.is_seeking,
            contest: served
                .summons
                .as_ref()
                .map(|summons| ReportedContest::new(summons, states, tongue)),
            verdict: served
                .verdict
                .as_ref()
                .map(|verdict| ReportedVerdict::new(verdict, states, tongue)),
        }
    }
}

impl ReportedRank {
    fn new(player: &RankedPlayer) -> Self {
        Self {
            name: player.name.to_string(),
            standing: player.standing,
        }
    }
}

impl ReportedKind {
    fn new(kind: &ContestKind, tournaments: &[TournamentState], tongue: ReportedTongue<'_>) -> Self {
        match kind {
            ContestKind::Ranked => Self {
                kind: "ranked",
                title: String::new(),
                left: 0,
                prize: None,
            },
            ContestKind::Tournament { name, left } => {
                let known = tournaments.iter().find(|tournament| tournament.name == *name);
                Self {
                    kind: "tournament",
                    title: known.map_or_else(|| name.to_string(), |known| tongue.read(&known.titles)),
                    left: *left,
                    prize: known.and_then(|known| known.prize.as_ref().map(|prize| tongue.read(prize))),
                }
            }
        }
    }
}

impl ReportedContest {
    fn new(summons: &Summons, tournaments: &[TournamentState], tongue: ReportedTongue<'_>) -> Self {
        let contest = &summons.contest;
        Self {
            about: ReportedKind::new(&contest.kind, tournaments, tongue),
            opponent: contest.opponent.name.to_string(),
            points: contest.opponent.points,
            is_met: summons.is_met,
            is_over: summons.report.is_some(),
        }
    }
}

impl ReportedVerdict {
    fn new(verdict: &Verdict, tournaments: &[TournamentState], tongue: ReportedTongue<'_>) -> Self {
        Self {
            about: ReportedKind::new(&verdict.kind, tournaments, tongue),
            opponent: verdict.opponent.to_string(),
            outcome: verdict.outcome,
            change: verdict.change,
            points: verdict.standing.points,
        }
    }
}

impl ReportedTournament {
    /// A tournament as it was told some time ago.
    fn new(state: &TournamentState, age: Duration, tongue: ReportedTongue<'_>) -> Self {
        let (step, starts_in) = match state.step {
            TournamentStep::Open { starts_in } => ("open", starts_in),
            TournamentStep::Playing => ("playing", None),
            TournamentStep::Over => ("over", None),
        };
        Self {
            name: state.name.to_string(),
            title: tongue.read(&state.titles),
            rules: state.rules,
            step,
            start: starts_in.and_then(|seconds| {
                ReportedMoment::in_time(Duration::from_secs(seconds.into()).saturating_sub(age))
            }),
            size: state.size,
            players: state.players.iter().map(PlayerName::to_string).collect(),
            is_in: state.is_in,
            rounds: state
                .rounds
                .iter()
                .map(|round| round.iter().map(ReportedMatch::new).collect())
                .collect(),
            prize: state.prize.as_ref().map(|prize| tongue.read(prize)),
            champion: state.champion.as_ref().map(PlayerName::to_string),
        }
    }
}

impl ReportedMatch {
    fn new(played: &BracketMatch) -> Self {
        let players = played.players.each_ref();
        Self {
            players: players.map(|player| player.as_ref().map(PlayerName::to_string)),
            winner: played.winner,
        }
    }
}

impl ReportedMoment {
    /// The moment that comes after some time, unless it is after the last one of the calendar.
    fn in_time(time: Duration) -> Option<Self> {
        let now = ZonedDateTime::now();
        let moment = now.checked_add(time).ok()?;
        Some(Self {
            month: moment.month(),
            day: moment.day(),
            hour: moment.hour(),
            minute: moment.minute(),
            is_today: moment.date() == now.date(),
        })
    }
}

impl ReportedTongue<'_> {
    /// A text of the server in the language of the player.
    fn read(self, texts: &BTreeMap<String, String>) -> String {
        let texts = LocalisedText(texts.clone());
        let languages = self.languages.iter().map(String::as_str);
        texts.in_languages(languages).unwrap_or_default().to_owned()
    }
}
