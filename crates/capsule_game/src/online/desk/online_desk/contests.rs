use std::time::Instant;

use anyhow::Context as _;
use capsule_network::account::PlayerName;
use capsule_network::service::{
    Contest, ContestReport, PlayerRequest, ServerMessage, ServerRefusal, TournamentName,
};
use capsule_screen::network::NetworkOrder;
use tracing::info;

use super::OnlineDesk;
use crate::activity::GameSession;
use crate::online::desk::{ContestRequest, DeskLine, DeskTrouble, ServedStep};
use crate::online::room::RoomEnd;

impl OnlineDesk {
    /// Asks the server something that needs what the battles of this computer are made of.
    pub(super) fn ask_contest(&mut self, request: ContestRequest) -> Result<(), DeskTrouble> {
        let known = self.known.as_ref().context("what the game is made of");
        let fingerprint = known.map_err(DeskTrouble::Failed)?.fingerprint.clone();
        let is_seeking = request == ContestRequest::Seek;
        self.ask_server(request.with(fingerprint))?;
        self.served.is_seeking |= is_seeking;
        Ok(())
    }

    /// Enters a tournament.
    pub(super) fn enter_tournament(&mut self, name: &str) -> Result<(), DeskTrouble> {
        let name = tournament(name)?;
        self.ask_contest(ContestRequest::Enter(name))
    }

    /// Leaves a tournament.
    pub(super) fn withdraw(&mut self, name: &str) -> Result<(), DeskTrouble> {
        let name = tournament(name)?;
        self.ask_server(PlayerRequest::Withdraw(name))
    }

    /// Does not look for anybody any more.
    pub(super) fn stop_seeking(&mut self) {
        self.served.is_seeking = false;
        // A server that is away does not remember it.
        let _ = self.ask_server(PlayerRequest::StopSeeking);
    }

    /// Asks the server something it can always answer.
    pub(super) fn ask_server(&self, request: PlayerRequest) -> Result<(), DeskTrouble> {
        let link = self.link().filter(|_| self.served.is_there);
        link.map(|link| link.request(request))
            .ok_or(DeskTrouble::ServerAway)
    }

    /// Hears what the server tells.
    pub(super) fn hear_server(&mut self, message: ServerMessage, now: Instant) {
        match &message {
            ServerMessage::Welcome(welcome) => {
                self.chest.open(welcome.gifts.clone());
                self.win(welcome.prizes.clone());
            }
            ServerMessage::Prizes(prizes) => self.win(prizes.clone()),
            _ => {}
        }
        match self.served.hear(message, now) {
            ServedStep::Nothing => {}
            ServedStep::Notice(notice) => self.notices.push(notice),
            ServedStep::Trouble(trouble) => self.refuse(&trouble),
            ServedStep::SeeksAgain => {
                if let Err(trouble) = self.ask_contest(ContestRequest::Seek) {
                    self.refuse(&trouble);
                }
            }
        }
    }

    /// Goes where a battle starts once the player waits for it.
    pub(super) fn follow_contest(&mut self) {
        let is_ready = self.is_ready();
        let summons = self.served.summons.as_mut();
        let Some(summons) = summons.filter(|summons| is_ready && !summons.is_met) else {
            return;
        };
        if let DeskLine::Open(line) = &self.line {
            info!(number = %summons.contest.number, "the player goes and plays a battle that counts");
            summons.is_met = true;
            line.link.meet(summons.contest.clone());
        }
    }

    /// The battle that the game which starts is for, when it counts for the server.
    pub(super) fn contest(&self) -> Option<Contest> {
        let summons = self.served.summons.as_ref().filter(|summons| summons.is_met)?;
        Some(summons.contest.clone())
    }

    /// Hears from the game of a battle that counts who has won it.
    pub fn hear_winner(&mut self, session: &GameSession) {
        for order in session.take_network_orders() {
            if let NetworkOrder::TellWinner(winner) = order
                && let Some(summons) = &self.served.summons
            {
                self.tell_end(summons.report_of(winner));
            }
        }
    }

    /// Whoever the player has to play against, as long as the battle has not started.
    pub fn opponent(&self) -> Option<PlayerName> {
        let summons = self.served.summons.as_ref();
        let summons = summons.filter(|summons| !summons.is_met && Instant::now() < summons.until);
        summons.map(|summons| summons.contest.opponent.name.clone())
    }

    /// Whether the player plays a battle that counts, whose winner nobody knows yet.
    pub fn awaits_winner(&self) -> bool {
        let summons = self.served.summons.as_ref();
        summons.is_some_and(|summons| summons.port.is_some() && summons.report.is_none())
    }

    /// Tells the server how the battle that counts ends when it is over before anybody has won it.
    pub(super) fn end_contest(&mut self, end: Option<&RoomEnd>) {
        if self.awaits_winner() {
            self.tell_end(match end {
                Some(RoomEnd::Deserted) => ContestReport::Alone,
                Some(RoomEnd::StatesDiffer(_)) => ContestReport::Broken,
                Some(RoomEnd::TooLate | RoomEnd::Failed(_)) | None => ContestReport::GivenUp,
            });
        }
    }

    /// Tells the server how the battle ends, which only the first report does.
    fn tell_end(&mut self, report: ContestReport) {
        let Some(summons) = self
            .served
            .summons
            .as_mut()
            .filter(|summons| summons.report.is_none())
        else {
            return;
        };
        summons.report = Some(report);
        let number = summons.contest.number;
        info!(%number, ?report, "a battle that counts is over");
        // The link keeps it until the server has judged the battle.
        if let Some(link) = self.link() {
            link.request(PlayerRequest::Report { number, report });
        }
    }
}

fn tournament(name: &str) -> Result<TournamentName, DeskTrouble> {
    name.parse()
        .map_err(|_| DeskTrouble::Server(ServerRefusal::UnknownTournament))
}
